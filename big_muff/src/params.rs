// Copyright (C) 2024-2026 Dave Mollen
// From dm-BigMuff, https://github.com/davemollen/dm-BigMuff
// Modified in 2026 for the LoopPad, Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

mod smooth;
use crate::noise_gate::{db_to_threshold, release_coefficient};
use smooth::LinearSmooth;
pub use smooth::Smoother;

pub struct Params {
  pub vol: LinearSmooth,
  pub tone: LinearSmooth,
  pub sustain: LinearSmooth,
  // Linear; 0 disables the gate. Read per sample but only set per block - the
  // gate compares against it rather than multiplying by it, so it needs no
  // smoothing.
  pub gate_threshold: f32,
  pub gate_release: f32,
  sample_rate: f32,
  release_ms: f32,
  is_initialized: bool,
}

impl Params {
  pub fn new(sample_rate: f32) -> Self {
    Self {
      vol: LinearSmooth::new(sample_rate, 20.),
      tone: LinearSmooth::new(sample_rate, 20.),
      sustain: LinearSmooth::new(sample_rate, 20.),
      gate_threshold: 0.,
      gate_release: release_coefficient(sample_rate, 80.),
      sample_rate,
      release_ms: 80.,
      is_initialized: false,
    }
  }

  pub fn set(&mut self, vol: f32, tone: f32, sustain: f32, gate_db: f32, release_ms: f32) {
    self.gate_threshold = db_to_threshold(gate_db);
    if release_ms != self.release_ms {
      self.release_ms = release_ms;
      self.gate_release = release_coefficient(self.sample_rate, release_ms);
    }

    if self.is_initialized {
      self.vol.set_target(vol * vol * vol);
      self.tone.set_target(tone);
      self.sustain.set_target(sustain);
    } else {
      self.vol.reset(vol * vol * vol);
      self.tone.reset(tone);
      self.sustain.reset(sustain);
      self.is_initialized = true;
    }
  }
}
