//! Smoke test of PipeWire audio on Linux, run by CI against the oldest
//! PipeWire openDJ supports (Debian 12's) with a null sink, and by hand:
//!
//! ```sh
//! pw-cli create-node adapter '{ factory.name=support.null-audio-sink
//!   node.name=opendj-smoke node.description="openDJ smoke sink"
//!   media.class=Audio/Sink audio.channels=2 }'
//! cargo test -p opendj-engine --test pipewire -- --ignored
//! ```
#![cfg(target_os = "linux")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const SINK: &str = "openDJ smoke sink";

#[test]
#[ignore = "needs a running PipeWire with the null sink above"]
fn plays_through_a_pipewire_output_by_name() {
    assert!(opendj_engine::on_pipewire(), "no PipeWire socket");
    opendj_engine::scan_devices(opendj_engine::DeviceScan::All);
    let outputs = opendj_engine::output_devices();
    let listed = outputs.iter().find(|d| d.name == SINK);
    assert!(listed.is_some(), "{SINK} not listed: {outputs:?}");
    assert_eq!(listed.unwrap().channels, 2);

    let host = cpal::default_host();
    let device = host
        .output_devices()
        .unwrap()
        .find(|d| d.description().is_ok_and(|x| x.name() == SINK))
        .expect("sink opens by name");
    let config = cpal::StreamConfig {
        channels: 2,
        sample_rate: 48_000,
        buffer_size: cpal::BufferSize::Fixed(128),
    };
    let frames = Arc::new(AtomicUsize::new(0));
    let largest = Arc::new(AtomicUsize::new(0));
    let errors = Arc::new(Mutex::new(Vec::new()));
    let stream = device
        .build_output_stream(
            config,
            {
                let frames = frames.clone();
                let largest = largest.clone();
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    data.fill(0.0);
                    frames.fetch_add(data.len() / 2, Ordering::Relaxed);
                    largest.fetch_max(data.len() / 2, Ordering::Relaxed);
                }
            },
            {
                let errors = errors.clone();
                move |e: cpal::Error| {
                    // No rtkit in CI's container: the engine plays on at
                    // normal priority, as here.
                    if e.kind() != cpal::ErrorKind::RealtimeDenied {
                        errors.lock().unwrap().push(e.to_string());
                    }
                }
            },
            None,
        )
        .expect("stream opens");
    stream.play().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    // Taken before the stream closes, which reports its node going away.
    let errors = errors.lock().unwrap().clone();
    drop(stream);
    let played = frames.load(Ordering::Relaxed);
    let largest = largest.load(Ordering::Relaxed);
    eprintln!("played {played} frames in 1 s, callbacks of up to {largest}");
    assert!(errors.is_empty(), "{errors:?}");
    assert!(played > 24_000, "the stream barely ran: {played} frames");
    assert!(largest <= 256, "128-frame buffers asked, got {largest}");
}
