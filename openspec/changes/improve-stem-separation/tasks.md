# Tasks

## 1. Benchmark spike (no app changes)

- [x] 1.1 Spleeter 4stems in Rust (`crates/separation`): weights converted to safetensors (`scripts/models/convert_spleeter.py`), STFT/iSTFT and masking in Rust; burn and CPU versions match a TensorFlow reference built from the original checkpoint to 69–78 dB SDR. HTDemucs through demucs-rs's burn port (vendored as `third_party/demucs-core`); no ONNX export needed
- [ ] 1.2 Time both with `stem-bench` (burn GPU: Metal and Vulkan; CPU) on a test Mac and on CI (Linux and Apple Silicon runners, `.github/workflows/stems-bench.yml`); `ort` + CoreML only if burn misses the bars
- [ ] 1.3 Pick the runtime; record the numbers in this design.md
- [x] 1.4 Neural Engine spike (Apple machines): Spleeter as one fp16 Core ML program (`scripts/models/convert_spleeter_coreml.py`, built with Core ML's MIL builder from the same safetensors), run through `objc2-core-ml` (`spleeter::coreml::Net`, Neural Engine / GPU / CPU); `stem-bench --coreml` and an ignored test against the CPU path; time it on a Mac with a Neural Engine (CI's Macs have none): on an Apple Silicon Mac a 6-minute track takes 4.2 s on the Neural Engine (85x real time, first window 0.09 s) against 27.8 s on the CPU path (13x)

## 2. Separation crate

- [x] 2.1 (v0.4) `crates/separation`: model download (GitHub release asset, SHA-256), STFT, Spleeter and HTDemucs on the chosen runtime, CPU fallback; unit tests on short generated signals
- [ ] 2.2 Worker: one queue for all decks, fast-tier priority, playhead-first ordering, pause on underruns/dropped frames
  - v0.4: Spleeter on load runs one track at a time on half the cores, from the cue point outwards, a chunk at a time (`spleeter::separate_in_chunks`); HQ jobs run one at a time. No playhead-first HQ or pausing yet
  - v1.0: tracks not at 44.1 kHz also get Spleeter stems a chunk at a time from the cue (resampled per chunk, `opendj_separation::rates`), instead of after the whole track
  - v1.0: HQ for a track on a deck runs playhead-first: HTDemucs takes its chunks from the deck's play position outwards, three ahead for each behind (`HtDemucs::separate_from`), with the same result as the whole track at once. Pausing is the background tasks panel's (#1008); no automatic pause on underruns yet
- [x] 2.3 Instant stems on the Neural Engine by default on Apple machines when 1.4 pays off: the Core ML package from the `stem-models` release (SHA-256 pinned), compiled once into the cache, CPU path as the fallback
- [x] 2.4 High-quality stems on the Neural Engine (Apple machines): the HTDemucs network as one fp16 Core ML program (`scripts/models/convert_htdemucs_coreml.py`, spectrograms and normalizing kept in Rust in fp32, `htdemucs::coreml::Net`), checked against burn and timed on a Mac with a Neural Engine, then used by default with burn on the GPU as the fallback
  - v0.9.7: on a Mac's real Neural Engine (fp16 only) both models drifted far from the CPU path (Spleeter about 15 dB, HTDemucs 14 to 26 dB per stem), so a muted stem stayed audible. CI's Macs have no Neural Engine, so its checks ran on the CPU. Instant stems now run through Core ML on the CPU (about 60x real time) and HQ through Core ML on the GPU (about 20x); HQ caches the Neural Engine may have made are separated again

## 3. Engine

- [x] 3.1 Two-layer stems store
  - v0.4: HQ stems replace the fast ones as a whole once decoded (`Stems::set_upgrade`).
  - v0.5: the swap is a 20 ms crossfade of the stems themselves under one read of the original (`Stems::mix_blend`, `STEM_UPGRADE_SECONDS`); test `high_quality_stems_take_over_without_a_click`. HTDemucs separates the whole track before writing it, so there is nothing to swap per chunk; revisit if HQ ever streams chunks (v1.0: it does, see 2.2; each stretch of HQ stems plays once it is there, with the 20 ms crossfade to it, and back to the fast stems ahead of a stretch not there yet, `Stems::has_around`, test `high_quality_stems_play_a_stretch_at_a_time`). Separated stems at full gain skip reading stem frames at all (the original plays), so a deck with stems costs no more than one without until a stem is turned down
- [x] 3.2 (v0.4) Original-preserving mix for separated tracks (`original − Σ(1 − g)·stem`); NI files keep the sum; tests that unity gains play the original exactly
- [x] 3.3 Cache only high-quality stems (three files, Other derived), keep reading old Demucs caches, size limit with least-recently-loaded eviction
  - v0.5: size limit (default 10 GB, Settings) with least-recently-loaded eviction (`cache::trim_stems`, a `last-used` file touched on load), never the decks' tracks; usage and Clear. Still four files (Other not derived yet)
  - v1.0: HTDemucs separations keep drums, bass and vocals; Other is the track less those three, made as the stems decode (`Decode::with_original`) and as they are separated, so all stems add up to the track. Four-file caches (older ones, the Demucs command) still load. HTDemucs stays loaded on the GPU between separations, and its kernels are compiled while the app is idle (`stems::warm_up_when_idle`)
- [x] 3.4 (v0.4) Keep the Demucs command as a fallback for one release (when the HTDemucs model can't be downloaded or the GPU run fails)

## 4. App

- [x] 4.1 Settings > Stems (under Analysis): Stems on load, Stems cache limit and usage, Clear, model download state. Background quality waits for a "Best" tier
  - v0.9.7: High quality stems switch (on by default): Analyze Track and loading a track also queue HTDemucs (`Engine::prepare_hq_stems_auto`); a track loaded on a deck goes to the front of the queue (`stems::separate_first`). Skipped for mixed sets and when only the CPU could run it
- [x] 4.2 (v0.4) STEMS pad page: VirtualDJ's 8 pads (Vocal, Instru, Bass, Acapella / Kick, HiHat, Stems FX, Instrumental), no level bars (levels on the stems knobs), right-click Prepare High Quality Stems; SEPARATE STEMS removed (2026-10-28)
- [x] 4.2b Quality badge on the STEMS page: INSTANT, HQ… while preparing, HQ (top-right pad's corner)
- [x] 4.3 Browser: stems mark for tracks with cached high-quality stems; Separate stems on a list, crate or set (v0.4 has Prepare High Quality Stems in the track menu, for one or several picked tracks)
  - v1.0: Stems column on track rows (#1008); Prepare HQ Stems for All on a crate, playlist, set or folder in the sidebar, queued in the background tasks panel; the STEMS pad badge shows the percent
- [x] 4.4 Update the user guide page website/book/src/guide/stems.md (v0.4, and v0.5 for the badge and Settings › Analysis › Stems)

## Workflow follow-up

- Archive the change once its PR is merged, so the main specs take its requirements.
