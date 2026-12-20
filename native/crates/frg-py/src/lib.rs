use std::sync::Mutex;

use frg_commands::Session;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

fn guarded<T>(f: impl FnOnce() -> T, fallback: impl FnOnce(String) -> T) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(payload) => {
            let detail = payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into());
            fallback(detail)
        }
    }
}

fn internal(detail: String) -> String {
    serde_json::json!({"ok": false, "error": {"code": "internal", "message": format!("the engine hit an internal error: {detail}")}}).to_string()
}

#[pyclass]
struct Engine {
    session: Mutex<Session>,
    cache: Mutex<Option<(u64, Vec<u8>)>>,
}

#[pymethods]
impl Engine {
    #[new]
    fn new() -> Self {
        Engine { session: Mutex::new(Session::default()), cache: Mutex::new(None) }
    }

    fn dispatch(&self, py: Python<'_>, name: &str, args_json: &str) -> PyResult<String> {
        Ok(py.detach(|| {
            let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            guarded(|| frg_commands::dispatch_json(&mut session, name, args_json).to_string(), internal)
        }))
    }

    fn epoch(&self) -> PyResult<u64> {
        let session = self.session.lock().map_err(|_| PyValueError::new_err("engine session poisoned"))?;
        Ok(session.epoch)
    }

    fn glb<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = {
            let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            match cache.as_ref() {
                Some((at, bytes)) if *at == session.epoch => bytes.clone(),
                _ => {
                    let made = guarded(|| frg_commands::glb(&session), |detail| Err(format!("the engine hit an internal error: {detail}")));
                    let bytes = made.map_err(PyValueError::new_err)?;
                    *cache = Some((session.epoch, bytes.clone()));
                    bytes
                }
            }
        };
        Ok(PyBytes::new(py, &bytes))
    }

    fn weights<'py>(&self, py: Python<'py>, joint: i32) -> PyResult<Bound<'py, PyBytes>> {
        let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        if !frg_weights::has_skin(&session.doc) {
            return Ok(PyBytes::new(py, &[]));
        }
        let bytes = guarded(|| frg_weights::joint_weights(&session.doc, joint), |detail| Err(format!("the engine hit an internal error: {detail}")));
        Ok(PyBytes::new(py, &bytes.map_err(PyValueError::new_err)?))
    }

    fn preview_pack<'py>(&self, py: Python<'py>, mesh: usize, iterations: usize, step: f32) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = {
            let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            guarded(|| frg_drive::preview::pack_bytes(&session.doc, mesh, iterations, step), |detail| Err(format!("the engine hit an internal error: {detail}")))
        };
        Ok(PyBytes::new(py, &bytes.map_err(PyValueError::new_err)?))
    }

    fn weight_counts(&self) -> PyResult<Vec<usize>> {
        let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        Ok(frg_weights::counts(&session.doc))
    }
}

#[pyfunction]
fn catalogue() -> String {
    frg_commands::catalogue().to_string()
}

#[pyfunction]
fn version() -> &'static str {
    frg_io::APP_VERSION
}

#[pyfunction]
fn form3d_version() -> &'static str {
    frg_io::engine_version()
}

#[pymodule]
fn frg_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Engine>()?;
    m.add_function(wrap_pyfunction!(catalogue, m)?)?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(form3d_version, m)?)?;
    Ok(())
}
