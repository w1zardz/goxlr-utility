use std::panic::catch_unwind;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Result, bail};
use cpal::ChannelCount;
use cpal::traits::{DeviceTrait, StreamTrait};
use log::warn;
use rb::{Consumer, RB, RbConsumer, RbProducer, SpscRb};

use crate::audio::{AudioInput, AudioSpecification, OpenInputStream};
use crate::cpal::cpal_config::CpalConfiguration;

pub struct CpalRecord {
    stream: cpal::Stream,
    stream_closed: Arc<AtomicBool>,
    dropped_callbacks: Arc<AtomicUsize>,

    // Use a shared heap-allocated read buffer (768 KiB) to avoid blowing thread stack..
    buffer_consumer: Consumer<f32>,
    read_buffer: Box<[f32]>,
}

// Set max 'interim' buffer size to 2s. This defines the maximum time between the audio being
// handled here, and the external reader pulling it out before samples are lost.
//
// This may seem a little high, but the buffered recorder needs to handle thread locks, mutexes,
// and redistributing the samples out to anything that needs them. This can lead to small delays
// when reading. When performing an EBU check on 30 seconds of silence, I've seen this take over a
// second. So we'll deal with it here.
const BUFFER_SIZE: usize = 48000 * 2 * 2;

impl OpenInputStream for CpalRecord {
    fn open(spec: AudioSpecification) -> Result<Box<dyn AudioInput>> {
        // Ok, grab the device we want to open..
        let device = match catch_unwind(|| CpalConfiguration::get_device(spec.device, true)) {
            Ok(Ok(device)) => device,
            Ok(Err(e)) => bail!("Error Fetching Device: {}", e),
            Err(e) => bail!("PANIC attempting to Fetch Device! {:#?}", e),
        };

        // Input
        let config = cpal::StreamConfig {
            channels: spec.spec.channels.count() as ChannelCount,
            sample_rate: cpal::SampleRate(spec.spec.rate),

            // Set the main read buffer at 10ms
            buffer_size: cpal::BufferSize::Fixed(960),
        };

        // Prepare the Read Buffer, grab the producer and consumer..
        let buffer = SpscRb::<f32>::new(BUFFER_SIZE);
        let buffer_producer = buffer.producer();
        let buffer_consumer = buffer.consumer();

        // Prepare a bool to close the reader if CPAL throws an error..
        let stream_closed = Arc::new(AtomicBool::new(false));
        let stream_closed_inner = stream_closed.clone();
        let dropped_callbacks = Arc::new(AtomicUsize::new(0));
        let dropped_callbacks_inner = dropped_callbacks.clone();

        let stream = device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                // Never log or allocate on the real-time audio callback thread.
                if buffer_producer.write(data).is_err() {
                    dropped_callbacks_inner.fetch_add(1, Ordering::Relaxed);
                }
            },
            move |e| {
                warn!("Error on Recording Stream, Stopping.. {}", e);
                stream_closed_inner.store(true, Ordering::Release);
            },
            None,
        )?;

        stream.play()?;

        Ok(Box::new(Self {
            stream,
            stream_closed,
            dropped_callbacks,

            read_buffer: vec![0.0; BUFFER_SIZE].into_boxed_slice(),
            buffer_consumer,
        }))
    }
}

impl AudioInput for CpalRecord {
    fn read(&mut self) -> Result<Vec<f32>> {
        let dropped = self.dropped_callbacks.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            warn!("Recording ring buffer overflowed ({dropped} callback chunks dropped)");
        }

        // Check if the Stream has been Closed by CPAL..
        if self.stream_closed.load(Ordering::Acquire) {
            bail!("Audio Stream has been closed.");
        }

        // Attempt a read on any samples which may be present in the buffer. It's not the
        // end of the world if this times out, it could just imply there are no samples currently
        // being sent to the channel. We'll let CPAL handle if something has errored.
        let timeout = Duration::from_millis(250);
        let read = self
            .buffer_consumer
            .read_blocking_timeout(&mut self.read_buffer, timeout);

        if let Ok(Some(samples)) = read {
            return Ok(Vec::from(&self.read_buffer[0..samples]));
        };

        // No samples passed in, or timeout hit, return an empty vec..
        Ok(vec![])
    }

    fn flush(&mut self) {
        let _ = self.stream.pause();
    }
}
