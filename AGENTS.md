# Правила проекта и память для ИИ-агентов (`w1zardz/goxlr-utility`)

Обязательно прочитать этот файл перед любыми изменениями кода, конфигов, CI или деплоем.

## 1. Статус форка и граница с upstream

- Этот репозиторий (`https://github.com/w1zardz/goxlr-utility`) — публичный MIT-форк [`GoXLR-on-Linux/goxlr-utility`](https://github.com/GoXLR-on-Linux/goxlr-utility) (`upstream`), сфокусированный на производительности, стабильности USB/KVM, безопасности и качестве Windows-демона (при сохранении совместимости со всеми 11 крейтами workspace, `goxlr-utility-ui`, `goxlr-client` и `MSI DeskSwitch`).
- **Жёсткий запрет на PR/issue в upstream с участием ИИ:** в `GoXLR-on-Linux/goxlr-utility` действует строгий `AI_POLICY.md`, запрещающий код и тексты, созданные с участием ИИ. **НИКОГДА** не открывать PR и не писать комментарии от ИИ в репозиториях организации `GoXLR-on-Linux`. Всю разработку вести в `w1zardz/goxlr-utility`, сохраняя лицензию `MIT` и атрибуцию оригинальных авторов.
- **Приватность и гигиена публичного репозитория:**
  - Никогда не коммитить личные пути с именем пользователя Windows/macOS, реальные серийные номера устройств, токены, логи, `.env`, дампы и временные файлы. В тестах использовать только фиктивные serial (например, `S190900000ABC`).
  - В коммитах, коде и описаниях **ноль публичного ИИ-авторства** и служебных трейлеров ИИ (репозиторий публичный). Автор коммитов — только `w1zardz`.
  - Коммитить строго явными путями (`git add -- <paths>`, `git commit -m "..." -- <paths>`).

## 2. Архитектура и граница ядерного драйвера Windows

- **Workspace (11 крейтов):** `usb`, `daemon`, `audio`, `launcher`, `client`, `ipc`, `types`, `profile`, `initialiser`, `scribbles`, `defaults`.
- **Ядерный драйвер (`goxlr_audio.sys 5.57.0.26390`):** закрытый проприетарный WHQL-подписанный драйвер Thesycon TUSBAudio (`goxlr_audioapi_x64.dll`, интерфейс `{024D0372-641F-4B7B-8140-F4DFE458C982}`).
  - Не патчить/не переподписывать `.sys` и не включать Windows Test Signing Mode (ломает античиты и ослабляет защиту ядра).
  - Каноническая стабильная версия драйвера для продакшна — **`5.57.0`** (ветка `5.68` относится к бета-прошивке с переименованием `Broadcast Stream Mix` → `Stream Mix 1/2`, ломающей существующие сцены OBS).
  - Стабильность USB под KVM (монитор/хаб) обеспечивается отключением `USB Selective Suspend` во всех схемах питания Windows и `MSPower_DeviceEnable = False` на xHCI Root Hub и USB-хабах цепочки GoXLR.

## 3. Жёсткие инварианты безопасности, памяти и производительности (не ломать!)

### 3.1. Windows USB / FFI (`usb/src/device/tusb/`)
- **Ноль UB в FFI (`tusbaudio.rs`):**
  - Никогда не передавать `&vec as *const _ as *mut u8` (это указатель на 24-байтовый заголовок `Vec` на стеке!) — использовать `[0_u8; N]` / `vec![0_u8; N]` и `.as_mut_ptr()`.
  - В `TUSBAUDIO_ReadDeviceNotification` передавать `*mut u32` (`&mut event_type`), никогда `&immutable_u32`; в `get_error()` проверять `res.is_null()` перед `CStr::from_ptr`.
  - Всегда проверять границы `read_len <= buffer.len()` перед чтением ответа драйвера; в `usb/src/device/base.rs` проверять минимальную длину каждого USB-ответа (`require_len`) вместо панического слайсинга; в `libusb/device.rs` проверять длину ответа в release-сборке (не только `debug_assert!`).
  - В `CM_Get_Device_Interface_List_SizeA` передавать `&mut length` типа `u32` (никогда не кастовать неизменяемый `&u64` в `*mut u32`).
  - Хранить `(driver_index, id)` в `discovered_devices` и сериализовать `detect_devices()` + `open_device_by_identifier()` под общим мьютексом (исключает index-shift и гонку перечисления).
  - Разбор `REG_MULTI_SZ` (`parse_multi_sz_interfaces`) обязан останавливаться на первом двойном NUL (`\0\0`) и сравнивать полный отсортированный список путей интерфейсов, а не только их количество — иначе быстрый KVM-переподхват (`1 → 1`) не вызывает `detect_devices()`.
  - Все Win32 `HANDLE` (`CreateEventA`), хэндлы TUSBAudio (`DeviceHandle`), а также фоновые циклы `TUSBAudioGoXLR` и `GoXLRUSB` обязаны освобождаться через RAII `Drop` (`EventHandleGuard`, `DeviceHandle::drop`, `TUSBAudioGoXLR::drop`, `GoXLRUSB::drop`).
- **Ноль busy-spin, deadlock и безопасный тёплый перезапуск (`device.rs`, `tusbaudio.rs`):**
  - В `await_data()` и `await_ready()` запрещены циклы `try_recv()` без сна. Использовать `std::sync::mpsc::sync_channel` + `recv_timeout(1s)` + `Mutex::get_mut()` (нулевая стоимость доступа, 0% CPU в ожидании).
  - В `event_loop` никогда не удерживать мьютекс `daemon_identifier` поверх отправки в каналы и всегда использовать неблокирующий `try_send` для `data_read` и `input_changed` (исключает AB-BA deadlock с `trigger_disconnect()`).
  - Перед полной инициализацией вендор-интерфейса (`read_response(0, 0, 0, 24)` + soft reset) проверять `is_device_initialised()` через `Command::ResetCommandIndex`: при тёплом перезапуске демона пропускать переинициализацию аудио, чтобы Windows не рвала 8 аудиоустройств GoXLR у OBS/Discord/браузера. Проверять длину ответа USB и в release-сборке (не только `debug_assert!`).

### 3.2. Потоки, таймеры и фоновая нагрузка (`daemon/`, `audio/`, `launcher/`)
- **Проверка официального `GoXLR App` (`daemon/src/platform/windows.rs`):**
  - **Запрещено** вызывать `sysinfo::ProcessRefreshKind::everything()` в периодическом таймере (открывает все процессы Windows и сжигает ~10% ядра в простое).
  - Использовать нативный Win32 `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)` с zero-alloc UTF-16 сравнением, запущенный в `tokio::task::spawn_blocking` не чаще 1 раза в 5 секунд.
- **Ограничение пулов потоков:**
  - `daemon/src/main.rs`: `#[tokio::main(worker_threads = 2)]`.
  - `daemon/src/servers/http_server.rs`: `.workers(2)` и не держать `app_data.write().await` вокруг отправки команд в `usb_tx`.
  - `launcher/src/main.rs`: `#[tokio::main(flavor = "current_thread")]`, `ProcessRefreshKind::nothing()`, проброс CLI-аргументов (`--config` и др.) при запуске `goxlr-daemon.exe`.
- **Таймеры, подключение устройств и diffing:**
  - `daemon/src/primary_worker.rs`: открывать, идентифицировать и инициализировать устройство (`open_and_identify_device` + `Device::new()` с чтением/бэкапом/применением профилей) вне главного `select!`-цикла (`tokio::spawn` + `spawn_blocking`, владение `SettingsHandle` внутри `Device`) с прогрессивным retry (`1s → 2s → 5s → 10s`), **generation-ID защитой** (`serial#gen`, `device_generations` + `pending_disconnect_generation`, чтобы запоздалый disconnect/event от старого USB-хэндла после быстрого KVM-переподхвата не мог выкинуть новое живое устройство) и буферизацией `early_input`, чтобы `GetStatus` в UI/DeskSwitch не подвисал во время attach; при `needs_fast_update()` только **приближать** дедлайн `update_sleep` (`shorten_sleep_deadline`), не отодвигая его назад непрерывным движением фейдеров; не делать лишний `.clone()` на `device.status().await`; забирать все поля конфига и путей за один read-lock (`SettingsHandle::snapshot_daemon_status()`) и кэшировать `autostart_enabled` (обновляя в `SetAutoStartEnabled` без `stat()` на каждый фейдер); кэшировать `last_status_json` и пропускать `serde_json::to_value` + `json_patch::diff`, когда `broadcast_tx.receiver_count() == 0`; чистить истёкшие записи `ignore_list`; использовать адаптивный `update_sleep` (`50 мс` при нажатых кнопках/активном сэмплере, `250 мс` в простое); не форсировать diff на каждом сыром чанке `FirmwareMessage` и синхронно переводить `UpdateState::Pause` перед спавном `do_firmware_update`.
  - `daemon/src/tray/windows.rs`: одиночный таймер `250 мс` с `KillTimer`, проверять `GetMessageW <= 0` (без UB при `-1`), не создавать алиасируемый `&mut` в `raw_window_proc` (использовать `&self` + `Cell`), вызов `DestroyIcon` после `Shell_NotifyIconW`, `NIM_DELETE` без декодирования PNG, `WTSUnRegisterSessionNotification` в `WM_DESTROY`, таймаут `4 с` в `WM_QUERYENDSESSION`, и обработка `PBT_APMRESUMEAUTOMATIC` + `PBT_APMRESUMESUSPEND` с дедупликацией.
  - `daemon/src/shutdown.rs`: использовать `tokio::sync::watch::channel(false)`, чтобы поздний `.clone()` после `trigger()` не зависал вечно.
- **Аудио, файлы, снапшоты и профили (`audio/`, `profile/`, `daemon/`):**
  - Все сохранения профилей, микрофонных профилей, пресетов (`write`/`write_preset`) и `settings.json` обязаны идти через `goxlr_profile_loader::atomic::atomic_write` (уникальный `.tmp` + `sync_all()` + один атомарный `rename`, без предварительного `remove_file`), с автобэкапом `settings.json.bak`, версионными снапшотами (`daemon/src/snapshots.rs`, 20 последних копий) и гарантированным откатом временного состояния `ProfileSettings::write_to()` при ошибке записи.
  - Ограничивать распакованный размер ZIP-записей в `Profile::load()` (`4 МБ` на `scribbleN.png`, `16 МБ` на `profile.xml`), очищать `buf.clear()` в циклах `quick_xml`, проверять `is_ascii()` перед hex-слайсингом цветов, `checked_sub(1)` на 1-based индексах и границы `SampleStack::transient_seq_position` при удалении/очистке треков.
  - Валидировать имена профилей/mic-профилей/пресетов/иконок через `validate_file_stem` / проверку компонентов пути (без `..`/`/`/`\`), не менять `self.name` до успешного сохранения.
  - Не размещать крупные аудио-буферы (`768 КБ` и т.п.) на стеке потока — использовать `Box<[f32]>` (`cpal_record.rs`), и не вызывать `warn!()` / аллокации в RT-колбэке WASAPI/CoreAudio (использовать `AtomicUsize`).
  - В `cpal_playback.rs`: не использовать бесконечный `write_blocking()` (использовать `write_blocking_timeout(50ms)` с проверкой `stream_closed`), не переаллоцировать буферы ресемплера и сливать ровно `input_frames_next() * channels` через `drain(..)` без потери хвоста.
  - В `cpal_config.rs` и `pulse_config.rs`: не паниковать через `.unwrap()` при исчезновении аудиоустройства и выходить из `PulseRuntime::connect()` при `State::Failed | State::Terminated`.
  - В `audio/src/recorder.rs` и `daemon/src/audio.rs`: ограничивать float-сэмплы перед конвертацией в signed 24-bit (`to_i24`), удалять `producer_id` через RAII `ProducerGuard`, делать `continue` после ошибки чтения в `listen()` (не падать на `input.unwrap().flush()` после >15 мин сна), шагать по `8 мс` (`384` кадра) в `is_audio()`, проверять `self.stop` внутри цикла `record()`, а в `AudioHandler::drop()` останавливать все активные записи/воспроизведения/задачи и завершать их потоки на фоновом `goxlr-audio-cleanup` треде, чтобы WAV гарантированно финализировался при KVM-отключении без утечек потоков.
  - В `audio/src/player.rs`: считать EBU R128 и прогресс в нативных кадрах до дублирования моно в стерео, обрезать блок по `stop_sample` **до** `audio_output.write()` (`trim_block_for_stop_sample`) и дописывать рассчитанный хвост последнего fade-блока **до** `break` (`apply_fade_out_block`), динамически расширять `SampleBuffer` под variable-block OGG/FLAC, не терять `restart_track` на границе `stop_sample`/EOF/`flush()` (`#273`).
  - Обновлять `self.encoder_states` при любой записи энкодера в железо и выставлять `state_updated = true` при удержании кнопки (`device.rs`, баг `#270` / PR `#271`).
  - В `daemon/src/files.rs` и `device.rs`: экранировать метасимволы через `glob::Pattern::escape`, проверять `event.paths.first()`, не паниковать на `.unwrap()` при обходе, блокировать `..`/абсолютные пути в `find_file_in_path` и `SampleFileIndex`, и валидировать сэмплы через однопроходный `SampleFileIndex::scan` в `spawn_blocking` вместо N рекурсивных `glob()`.

### 3.3. Безопасность локального HTTP, WebSocket и IPC API
- `daemon/src/servers/pipe_security.rs` + `ipc_server.rs`: на Windows именованный канал `\\.\pipe\goxlr.socket` обязан создаваться с SDDL `D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;{SID})`; в `spawn_ipc_server` обрабатывать ошибки `listener.accept()` без отключения ветки `select!`; в `ipc_tidy` ставить таймаут `2 с`.
- `daemon/src/servers/http_server.rs`: держать `RwLock` только вокруг кэша `scribble_state` (ключ `(serial, FaderName)`), не блокировать HTTP/WS поверх `.await` или PNG-рендера (`spawn_blocking`); проверять заголовок `Origin` на `/api/websocket`, `/api/command` и `/firmware-upload/{serial}`; в `websocket()` обрабатывать `RecvError::Lagged` пересинхронизацией/закрытием и держать ping/pong watchdog + таймаут отправки (буфер broadcast `128`).
- `daemon/src/events.rs` и `primary_worker.rs`: `SetActivatorPath` и `EventTriggers::Activate` разрешают только абсолютный локальный (не UNC, без `..`) путь к `goxlr-utility-ui` / `goxlr-utility-ui.exe` и запускают его напрямую через `Command::new(path)` без разбора аргументов командной строки (закрывает argument-injection RCE). TTS отправляется неблокирующим `try_send`.
- `/firmware-upload/{serial}` и `firmware_update.rs`: валидировать `serial`, писать во временный файл с уникальным именем, возвращать реальную ошибку при отказе `RunFirmwareUpdate`, ставить паузу `100 мс` в `hardware_verify`/`hardware_write`, таймаут в `download_firmware` и проверку `response.count > 0` в `validate_upload`.
- `ipc/src/clients/web/web_client.rs`, `client/`, `launcher/`: переиспользовать единый `reqwest::Client` с таймаутом, разрешать `goxlr-client --status` / `--status-json` / `diagnostics` при 0 подключённых устройств, измерять живой USB RTT (`p50/p95/max`) через `goxlr-client diagnostics`, проверять `mixer.router[input][output]` в таблице маршрутизации, и делать короткие ретраи IPC в `goxlr-launcher`.
- Встроенный UI (`daemon/web-content/index.html`): сохранять расширенную боковую панель профилей микрофона (`320px`) и `MutationObserver` с `title`-подсказками для `.left_side`, чтобы длинные имена профилей не обрезались вслепую.

### 3.4. macOS 26 Tahoe CoreAudio и кроссплатформенный CI (Rust 1.100+)
- `daemon/src/platform/macos/core_audio.rs` + `runtime.rs`: сохранять `IOAudioEngine` VID/PID + CoreAudio HAL fallback для macOS Tahoe (`tahoe_tests`); освобождать все IOKit-объекты через RAII `IOObjectGuard` (`IOObjectRelease`), проверять статус `IORegistryEntryCreateCFProperties` и использовать `wrap_under_create_rule`, вызывать `CFRelease` для `CFMutableArray`, откатывать частично созданные агрегаты при ошибке в `create_devices`, уничтожать все агрегаты в `destroy_devices` без раннего `?`, и всегда регистрировать `SIGTERM` даже при выключенном `HANDLE_MACOS_AGGREGATES`.
- В `.github/workflows/build.yml` и `.github/workflows/portable-release.yml` для `windows-latest` перед `cargo check/build --all-features` создавать `target/{debug,release}/examples` и `target/{debug,release}/build/examples` (обход бага `build.rs` крейта `tolk-sys 0.2.2` с новым layout Cargo).
- Теги `v*` автоматически собирают и публикуют 3-ОС релизные архивы (Windows x64, macOS Apple Silicon ARM64, Linux x64 + `SHA256SUMS.txt`) через `.github/workflows/portable-release.yml`.

## 4. Обязательные проверки перед коммитом и установкой

1. Форматирование: `cargo fmt --all -- --check`
2. Юнит-тесты Rust: `cargo test --workspace`
3. Строгий Clippy: `cargo clippy --all-targets --all-features -- -D warnings`
4. Тесты мониторинга экосистемы: `python -m unittest discover -s scripts -p "test_*.py"`
5. Релизная сборка (`[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`):
   `cargo build --release --all-features -p goxlr-daemon -p goxlr-launcher`
6. **Живая проверка на Windows (разделять unit-тесты и живое железо!):**
   - Перед заменой бинарников в `%LOCALAPPDATA%\Programs\GoXLR Utility` всегда проверять наличие бэкапа предыдущей рабочей версии.
   - Останавливать старый демон через `{"Daemon":"StopDaemon"}`, копировать собранные бинарники, сверять SHA-256.
   - Запускать `goxlr-daemon.exe --config "%USERPROFILE%\.deskswitch\GoXLR-Utility\settings.json"` в интерактивной сессии (вне Job Object оболочки агента, например через одноразовую задачу Task Scheduler) и в **отдельной** команде подтверждать:
     - процесс выжил,
     - `http://127.0.0.1:14564/api/get-devices` возвращает микшер и активные профили,
     - живой USB `SetVolume` отрабатывает за единицы миллисекунд,
     - `goxlr-launcher.exe` открывает/фокусирует нативное окно `goxlr-utility-ui.exe` (0 новых процессов браузера),
     - 10-секундный замер простоя: CPU < 1% одного ядра (~20–30 мс на 5 с), потоки ≤ 22, Private RAM ≤ 12 МБ, `DeskSwitch` без ошибок.

## 5. Мониторинг экосистемы GoXLR (форки, конкуренты, драйверы, прошивки)

- Конфигурация источников: `scripts/ecosystem-watchlist.json`.
- Скрипт мониторинга (stdlib Python 3, без внешних зависимостей): `scripts/monitor_ecosystem.py`.
- Локальный запуск на Windows: `powershell -ExecutionPolicy Bypass -File scripts/Monitor-GoXlrEcosystem.ps1`.
- Автоматический запуск в CI: `.github/workflows/ecosystem-monitor.yml` (ежедневно по cron и вручную через `workflow_dispatch`).
- Артефакты отчёта: `docs/ecosystem-status.json`, `docs/ECOSYSTEM-REPORT.md` и полный срез всех форков [`docs/FORKS-AUDIT.md`](docs/FORKS-AUDIT.md).
- Монитор обязан проверять **все страницы форков и не-дефолтные ветки** (`inspect_non_default_branches: true`), чтобы не пропускать форки, ведущие разработку в feature-ветках/PR (`7ejal`, `Yolo-TM`, `kajusnau`, `takashiski`, `AnthonyFuller`).
- **Регламент разбора находок мониторинга:**
  1. Новые коммиты/релизы в `upstream` (`GoXLR-on-Linux/goxlr-utility`): проверить `git fetch upstream`, оценить применимость и смержить/перенести без регрессий наших инвариантов.
  2. Новые коммиты в активных форках и конкурентных репозиториях (`SlopXLR`, `goxlr-excellent`, `GoXLR-Reviveware`, `NovaXLR`, `MyNamesEMurray`, `powange/goxlr-desk`, `nichtlegacy`, `sg448`, `pipeweaver`): проверять суть проблемы в нашем собственном коде; **не копировать слепо** чужой код без проверки лицензии и воспроизведения дефекта — перепроверять первопричину, писать чистый минимальный фикс с тестами и проверять совместимость с `DeskSwitch` и `goxlr-utility-ui`.
  3. Обновления драйверов / `UpdateManifest_v3.xml`: фиксировать изменения версий/хешей в отчёте; на бета-ветку драйвера/прошивки (`5.68` / `1.5.x`) автоматически не переходить, пока не подтверждена полная совместимость аудиоканалов OBS.
