use crate::Health;

/// Health that comes back by itself, once nothing has hurt its owner for a while.
pub struct Regeneration {
    source: String,
    per_second: f32,
    delay: f64,
    since_hurt: f64,
    on_full: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Regeneration {
    /// Gives back `per_second` health each second, starting `delay` seconds after the last hit.
    /// `source` names what it comes from, such as `"ring"`.
    #[must_use]
    pub fn new(source: &str, per_second: f32, delay: f64) -> Self {
        Self {
            source: source.to_owned(),
            per_second,
            delay,
            since_hurt: 0.0,
            on_full: None,
        }
    }

    /// Calls this whenever health becomes full again.
    pub fn on_full(&mut self, callback: impl Fn() + Send + Sync + 'static) {
        self.on_full = Some(Box::new(callback));
    }

    /// What it comes from.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Starts the delay again. Call it for every hit.
    pub fn hurt(&mut self) {
        self.since_hurt = self.delay;
    }

    /// Lets `dt` seconds pass. Returns how much health really came back: 0 while the delay runs.
    pub fn advance(&mut self, health: &mut Health, dt: f64) -> f32 {
        self.since_hurt += dt;
        if self.since_hurt > self.delay {
            return 0.0;
        }
        let before = health.current();
        health.heal(self.per_second);
        if health.current() >= health.max()
            && let Some(on_full) = &self.on_full
        {
            on_full();
        }
        before
    }
}
