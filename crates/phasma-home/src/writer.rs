//! Écritures dans COSMIC hors de l'interface (LNX-71) : un seul fil, dans l'ordre des demandes.
//! Si plusieurs demandes attendent, seule la dernière est faite (les autres sont périmées).
//! Un échec est signalé pour que l'accueil redemande au tour suivant.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

pub struct LatestWriter<T> {
    tx: mpsc::Sender<T>,
    failed: Arc<AtomicBool>,
}

impl<T: Send + 'static> LatestWriter<T> {
    /// Lance le fil d'écriture ; `work` fait une demande et dit ce qui a été fait.
    pub fn new(work: impl Fn(&T) -> Result<String, String> + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<T>();
        let failed = Arc::new(AtomicBool::new(false));
        let flag = failed.clone();
        std::thread::spawn(move || {
            while let Ok(mut job) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    job = newer;
                }
                match work(&job) {
                    Ok(msg) => {
                        eprintln!("{msg}");
                        flag.store(false, Ordering::SeqCst);
                    }
                    Err(e) => {
                        eprintln!("COSMIC non mis au style : {e}");
                        flag.store(true, Ordering::SeqCst);
                    }
                }
            }
        });
        Self { tx, failed }
    }

    pub fn send(&self, job: T) {
        // Fil arrêté (ne peut arriver qu'après une panique de `work`) : rien à faire.
        let _ = self.tx.send(job);
    }

    /// Vrai (une fois) si la dernière écriture a échoué.
    pub fn take_failed(&self) -> bool {
        self.failed.swap(false, Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    #[test]
    fn one_at_a_time_in_order_and_stale_requests_skipped() {
        let done = Arc::new(Mutex::new(Vec::new()));
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let gate = Mutex::new(gate_rx);
        let log = done.clone();
        let w = LatestWriter::new(move |n: &u32| {
            // La première demande attend qu'on la libère : les suivantes s'accumulent.
            if *n == 1 {
                gate.lock().unwrap().recv().unwrap();
            }
            log.lock().unwrap().push(*n);
            if *n == 5 {
                Err("refus".into())
            } else {
                Ok(format!("{n}"))
            }
        });
        w.send(1);
        std::thread::sleep(Duration::from_millis(100));
        for n in 2..=4 {
            w.send(n);
        }
        gate_tx.send(()).unwrap();
        let wait = |len: usize| {
            for _ in 0..100 {
                if done.lock().unwrap().len() >= len {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        wait(2);
        assert_eq!(*done.lock().unwrap(), vec![1, 4], "2 et 3 périmées");
        assert!(!w.take_failed());
        w.send(5);
        wait(3);
        std::thread::sleep(Duration::from_millis(50));
        assert!(w.take_failed(), "échec signalé");
        assert!(!w.take_failed(), "une seule fois");
    }
}
