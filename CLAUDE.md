# Краткая памятка для ИИ-агентов (`w1zardz/goxlr-utility`)

Перед любой работой прочитать [AGENTS.md](AGENTS.md).

## Главные правила

1. **Только наш форк (`w1zardz/goxlr-utility`, MIT):** в `GoXLR-on-Linux/goxlr-utility` действует `AI_POLICY.md` с запретом AI-кода — PR/комментарии в upstream от ИИ строго запрещены.
2. **Публичный репозиторий:** без личных имён пользователей, реальных серийников, секретов, служебных трейлеров и любого ИИ-авторства. Автор коммитов — `w1zardz`, коммиты строго явными путями (`-- <paths>`).
3. **Не ломать инварианты Windows/Rust:**
   - `usb/src/device/tusb/`: ноль UB (`[0_u8; 1024]`, `&mut u32`, проверка `read_len <= len`), RAII `Drop` для хэндлов, `sync_channel` + `recv_timeout` + `try_send` (без busy-spin), сравнение списка `REG_MULTI_SZ` путей для KVM hotplug.
   - `daemon/`: `worker_threads = 2`, `.workers(2)`, Win32 `CreateToolhelp32Snapshot` в `spawn_blocking` (5 с, без `sysinfo::ProcessRefreshKind::everything()`), пропуск JSON-diff при 0 WS-подписчиках, адаптивный `update_sleep` (`50/250 мс`), проверка `Origin` + запрет RCE в `SetActivatorPath`/`Activate` + валидация `serial` при загрузке прошивки.
   - `audio/`: `Box<[f32]>` в `CpalRecord`, zero-alloc ресемплинг в `CpalPlayback`, не терять `restart_track` при `stop_sample`/EOF/`flush` (`#273`), ноль `.unwrap()` на чтении/выводе.
4. **Обязательные ворота проверки:** `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo clippy --all-targets --all-features -- -D warnings`, `python -m unittest discover -s scripts -p "test_*.py"`, `cargo build --release --all-features -p goxlr-daemon -p goxlr-launcher`, плюс живой тест на Windows после деплоя.
5. **Мониторинг форков, конкурентов и драйверов:** `scripts/Monitor-GoXlrEcosystem.ps1` (или `python scripts/monitor_ecosystem.py`), отчёт в `docs/ECOSYSTEM-REPORT.md`.
