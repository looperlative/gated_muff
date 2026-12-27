// Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

// Noise gate for the fuzz. Not part of upstream dm-BigMuff.
//
// The level is DETECTED ON THE CLEAN INPUT but the gain is APPLIED TO THE FUZZ
// OUTPUT. The fuzz squashes everything to a near-constant level, so after it a
// decaying note and the hiss between notes look the same; before it the note
// tail is still falling away and the noise floor is still well below it.
// Applying the gain after the fuzz removes both the amplified input noise and
// the noise the gain stages add themselves.

// Below this threshold the gate is disabled outright and the pedal is stock.
pub const GATE_OFF_DB: f32 = -80.;
// Close this far below the open threshold, so a tail hovering at the threshold
// does not chatter.
const HYSTERESIS: f32 = 0.5; // -6 dB
const HOLD_MS: f32 = 20.;
const ENVELOPE_DECAY_MS: f32 = 10.;
const ATTACK_MS: f32 = 1.;
// The release time is how long the gain takes to fall 60 dB.
const RELEASE_DEPTH: f32 = 0.001;
// Gains this close to either end snap to it: the open gate is exactly unity and
// the closed one exactly silent, with no denormals left decaying in between.
const SNAP: f32 = 1e-4;

pub fn db_to_threshold(db: f32) -> f32 {
  if db <= GATE_OFF_DB {
    0.
  } else {
    10_f32.powf(db / 20.)
  }
}

pub fn release_coefficient(sample_rate: f32, release_ms: f32) -> f32 {
  let samples = (release_ms.max(1.) * 0.001 * sample_rate).max(1.);
  RELEASE_DEPTH.powf(samples.recip())
}

pub struct NoiseGate {
  envelope: f32,
  envelope_decay: f32,
  attack: f32,
  hold_samples: usize,
  hold_counter: usize,
  is_open: bool,
  gain: f32,
}

impl NoiseGate {
  pub fn new(sample_rate: f32) -> Self {
    Self {
      envelope: 0.,
      envelope_decay: (-1. / (ENVELOPE_DECAY_MS * 0.001 * sample_rate)).exp(),
      attack: 1. - (-1. / (ATTACK_MS * 0.001 * sample_rate)).exp(),
      hold_samples: (HOLD_MS * 0.001 * sample_rate) as usize,
      hold_counter: 0,
      is_open: true,
      gain: 1.,
    }
  }

  // `threshold` is linear (see db_to_threshold); 0 disables the gate.
  // `release` is a per-sample multiplier from release_coefficient().
  pub fn process(&mut self, detect: f32, signal: f32, threshold: f32, release: f32) -> f32 {
    if threshold <= 0. {
      self.is_open = true;
      self.hold_counter = self.hold_samples;
      self.gain = 1.;
      return signal;
    }

    let level = detect.abs();
    self.envelope = if level > self.envelope {
      level
    } else {
      self.envelope * self.envelope_decay
    };

    if self.envelope > threshold {
      self.is_open = true;
      self.hold_counter = self.hold_samples;
    } else if self.envelope < threshold * HYSTERESIS {
      if self.hold_counter > 0 {
        self.hold_counter -= 1;
      } else {
        self.is_open = false;
      }
    }

    if self.is_open {
      if self.gain < 1. {
        self.gain += (1. - self.gain) * self.attack;
        if self.gain > 1. - SNAP {
          self.gain = 1.;
        }
      }
    } else if self.gain > 0. {
      self.gain *= release;
      if self.gain < SNAP {
        self.gain = 0.;
      }
    }

    signal * self.gain
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const SR: f32 = 48000.;

  fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32 * 2. - 1.
  }

  #[test]
  fn off_passes_everything_untouched() {
    let mut gate = NoiseGate::new(SR);
    let thr = db_to_threshold(GATE_OFF_DB);
    let rel = release_coefficient(SR, 80.);
    assert_eq!(thr, 0.);
    let mut seed = 1;
    for _ in 0..SR as usize {
      let x = noise(&mut seed) * 1e-5;
      let y = 0.3 * noise(&mut seed);
      assert_eq!(gate.process(x, y, thr, rel), y);
    }
  }

  #[test]
  fn quiet_input_closes_to_exact_silence() {
    let mut gate = NoiseGate::new(SR);
    let thr = db_to_threshold(-50.);
    let release_ms = 80.;
    let rel = release_coefficient(SR, release_ms);
    let mut seed = 2;
    // Noise floor at about -70 dB: well under the threshold.
    // 60 dB takes release_ms, 80 dB (SNAP) takes 4/3 of it; allow for the hold
    // and the envelope decaying away from the gate's initial open state.
    let budget = ((HOLD_MS + ENVELOPE_DECAY_MS * 10. + release_ms * 1.4) * 0.001 * SR) as usize;
    let mut last = 1.;
    for _ in 0..budget {
      last = gate.process(noise(&mut seed) * 3e-4, 0.5, thr, rel);
    }
    assert_eq!(last, 0.);
    for _ in 0..SR as usize {
      assert_eq!(gate.process(noise(&mut seed) * 3e-4, 0.5, thr, rel), 0.);
    }
  }

  #[test]
  fn loud_input_opens_and_reaches_unity() {
    let mut gate = NoiseGate::new(SR);
    let thr = db_to_threshold(-50.);
    let rel = release_coefficient(SR, 80.);
    for _ in 0..SR as usize {
      gate.process(0., 0.5, thr, rel);
    }
    assert_eq!(gate.process(0., 0.5, thr, rel), 0.);
    // A -20 dB 220 Hz note.
    let mut out = 0.;
    for n in 0..(0.02 * SR) as usize {
      let x = 0.1 * (std::f32::consts::TAU * 220. * n as f32 / SR).sin();
      out = gate.process(x, 0.5, thr, rel);
    }
    assert_eq!(out, 0.5);
  }

  #[test]
  fn hysteresis_holds_a_level_between_the_thresholds() {
    let mut gate = NoiseGate::new(SR);
    let thr = db_to_threshold(-40.);
    let rel = release_coefficient(SR, 80.);
    // Open it, then sit at -43 dB: below the open threshold, above the close one.
    for n in 0..(0.05 * SR) as usize {
      let x = 0.1 * (std::f32::consts::TAU * 220. * n as f32 / SR).sin();
      gate.process(x, 1., thr, rel);
    }
    let a = db_to_threshold(-43.);
    for n in 0..SR as usize {
      let x = a * (std::f32::consts::TAU * 220. * n as f32 / SR).sin();
      assert_eq!(gate.process(x, 1., thr, rel), 1.);
    }
  }
}
