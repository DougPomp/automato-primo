//! Abstracao minima de plataforma para permitir compilacao identica em nativo e `wasm32-unknown-unknown`.

#[cfg(not(target_arch = "wasm32"))]
pub struct Timer {
    start: std::time::Instant,
}

#[cfg(not(target_arch = "wasm32"))]
impl Timer {
    pub fn now() -> Self {
        Self {
            start: std::time::Instant::now(),
        }
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
}

#[cfg(target_arch = "wasm32")]
pub struct Timer;

#[cfg(target_arch = "wasm32")]
impl Timer {
    pub fn now() -> Self {
        Self
    }

    pub fn elapsed_ms(&self) -> f64 {
        0.0
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run_parallel<F>(n_threads: usize, f: F)
where
    F: Fn(usize) + Send + Sync,
{
    let nt = n_threads.max(1);
    if nt == 1 {
        f(0);
        return;
    }
    let f_ref = &f;
    std::thread::scope(|scope| {
        for tid in 0..nt {
            scope.spawn(move || f_ref(tid));
        }
    });
}

#[cfg(target_arch = "wasm32")]
pub fn run_parallel<F>(_n_threads: usize, f: F)
where
    F: Fn(usize) + Send + Sync,
{
    f(0);
}
