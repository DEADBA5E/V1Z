//! What the GPU said about a scene as it was made.

#[cfg(not(target_arch = "wasm32"))]
pub fn check(_: &str, scope: wgpu::ErrorScopeGuard) -> Option<String> {
    pollster::block_on(scope.pop()).map(|e| e.to_string())
}

/// A browser answers later, so what it says waits in [`late`].
#[cfg(target_arch = "wasm32")]
pub fn check(name: &str, scope: wgpu::ErrorScopeGuard) -> Option<String> {
    let (name, answer) = (name.to_owned(), scope.pop());
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(e) = answer.await {
            LATE.with_borrow_mut(|late| late.push((name, e.to_string())));
        }
    });
    None
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static LATE: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(vec![]) };
}

/// The scenes a browser has refused since the last call, and why.
#[cfg(target_arch = "wasm32")]
pub fn late() -> Vec<(String, String)> {
    LATE.take()
}
