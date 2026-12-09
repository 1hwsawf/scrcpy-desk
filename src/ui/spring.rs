use eframe::egui;

/// Harmonic spring presets tuned to match iOS 26 Fluid Interface feel in `ios.html`.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringPreset {
    /// Control Center / Cover Sheet slides (`k=260, zeta=0.86`).
    Gentle,
    /// Home pager swipe, dynamic pill morph, tab switching (`k=420, zeta=0.80`).
    Snappy,
    /// Dynamic Island pop, icon wobble / micro-interactions (`k=380, zeta=0.66`).
    Bouncy,
    /// Crisp button press detent & immediate snap (`k=560, zeta=0.92`).
    Stiff,
}

impl SpringPreset {
    pub fn params(self) -> (f32, f32) {
        match self {
            Self::Gentle => (260.0, 0.86),
            Self::Snappy => (420.0, 0.80),
            Self::Bouncy => (380.0, 0.66),
            Self::Stiff => (560.0, 0.92),
        }
    }
}

/// 1D damped harmonic spring with 4x sub-stepping and 25ms max-dt frame clamping.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32, preset: SpringPreset) -> Self {
        let (stiffness, damping_ratio) = preset.params();
        Self::with_params(initial, stiffness, damping_ratio)
    }

    pub fn with_params(initial: f32, stiffness: f32, damping_ratio: f32) -> Self {
        let k = stiffness.max(1.0);
        let zeta = damping_ratio.max(0.05);
        let damping = 2.0 * zeta * k.sqrt();
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness: k,
            damping,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    #[allow(dead_code)]
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.001 && self.velocity.abs() < 0.01
    }

    /// Advances the spring simulation; returns `true` while still animating so callers can request repaint.
    pub fn step(&mut self, dt_raw: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let dt = dt_raw.clamp(0.0, 0.025);
        if dt <= 0.0 {
            return true;
        }
        let sub_dt = dt * 0.25;
        for _ in 0..4 {
            let acc = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += acc * sub_dt;
            self.value += self.velocity * sub_dt;
        }
        if !self.value.is_finite() || !self.velocity.is_finite() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    /// Helper for `egui::Context`: steps using current `stable_dt` and keeps repainting while active.
    #[allow(dead_code)]
    pub fn tick_ctx(&mut self, ctx: &egui::Context) -> f32 {
        let dt = ctx.input(|i| i.stable_dt);
        if self.step(dt) {
            ctx.request_repaint();
        }
        self.value
    }
}

/// 2D harmonic spring convenience wrapper for floating Dynamic Island / card coordinates.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Spring2D {
    pub x: Spring,
    pub y: Spring,
}

#[allow(dead_code)]
impl Spring2D {
    pub fn new(x: f32, y: f32, preset: SpringPreset) -> Self {
        Self {
            x: Spring::new(x, preset),
            y: Spring::new(y, preset),
        }
    }

    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.set_target(x);
        self.y.set_target(y);
    }

    pub fn snap(&mut self, x: f32, y: f32) {
        self.x.snap(x);
        self.y.snap(y);
    }

    pub fn tick_ctx(&mut self, ctx: &egui::Context) -> egui::Vec2 {
        let dt = ctx.input(|i| i.stable_dt);
        let a = self.x.step(dt);
        let b = self.y.step(dt);
        if a || b {
            ctx.request_repaint();
        }
        egui::vec2(self.x.value, self.y.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_without_explosion_on_large_dt() {
        let mut s = Spring::new(0.0, SpringPreset::Snappy);
        s.set_target(1.0);
        for _ in 0..160 {
            s.step(1.0); // Frame spike > 25ms must clamp safely
            assert!(s.value.is_finite());
        }
        assert!((s.value - 1.0).abs() < 0.002);
        assert!(s.is_settled());
    }

    #[test]
    fn bouncy_overshoots_while_stiff_tracks_smoothly() {
        let mut bouncy = Spring::new(0.0, SpringPreset::Bouncy);
        let mut stiff = Spring::new(0.0, SpringPreset::Stiff);
        bouncy.set_target(1.0);
        stiff.set_target(1.0);
        let mut max_bouncy = 0.0_f32;
        let mut max_stiff = 0.0_f32;
        for _ in 0..90 {
            bouncy.step(0.016);
            stiff.step(0.016);
            max_bouncy = max_bouncy.max(bouncy.value);
            max_stiff = max_stiff.max(stiff.value);
        }
        assert!(max_bouncy > 1.02);
        assert!(max_stiff < 1.005);
    }
}
