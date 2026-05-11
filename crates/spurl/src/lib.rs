pub use spurl_macro::main;

#[cfg(target_arch = "wasm32")]
pub use wasm_bindgen;

#[cfg(target_arch = "wasm32")]
pub mod prelude {
    pub use wasm_bindgen::prelude::*;
}

pub mod renderer;

use std::sync::Arc;

use eyre::{WrapErr, eyre};
use renderer::Renderer;
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize, Size},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

pub type Result<T = ()> = eyre::Result<T>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0.0, 0.0, 0.0);

    pub const fn rgb(r: f64, g: f64, b: f64) -> Self {
        Self { r, g, b, a: 1.0 }
    }
}

impl From<Color> for wgpu::Color {
    fn from(color: Color) -> Self {
        Self {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WindowOptions {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub resizable: bool,
}

impl WindowOptions {
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            resizable: true,
        }
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    fn attributes(&self) -> WindowAttributes {
        Window::default_attributes()
            .with_title(self.title.clone())
            .with_resizable(self.resizable)
            .with_inner_size(Size::Physical(PhysicalSize::new(self.width, self.height)))
    }
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self::new("Spurl", 960, 540)
    }
}

pub struct Frame {
    clear_color: Color,
    mouse_position: Option<PhysicalPosition<f64>>,
    size: PhysicalSize<u32>,
    window: Arc<Window>,
}

impl Frame {
    pub fn clear(&mut self, color: Color) {
        self.clear_color = color;
    }

    pub fn get_mouse_position(&self) -> Option<PhysicalPosition<f64>> {
        self.mouse_position
    }

    pub fn get_mouse_position_normalized(&self) -> Option<(f64, f64)> {
        let position = self.mouse_position?;
        let width = self.size.width.max(1) as f64;
        let height = self.size.height.max(1) as f64;

        Some((
            (position.x / width).clamp(0.0, 1.0),
            (position.y / height).clamp(0.0, 1.0),
        ))
    }

    pub fn get_title(&self) -> String {
        self.window.title()
    }

    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);

        #[cfg(target_arch = "wasm32")]
        {
            if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
                doc.set_title(title);
            }
        }
    }
}

pub struct State {
    window: Arc<Window>,
    renderer: Renderer,
    frame: Frame,
}

impl State {
    pub fn draw(&mut self, render: impl FnOnce(&mut Frame)) -> Result<()> {
        self.frame.clear_color = Color::BLACK;
        self.frame.size = self.renderer.size();

        render(&mut self.frame);
        self.renderer.render(self.frame.clear_color);

        Ok(())
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }
}

pub fn run(app: impl FnMut(&mut State) -> Result<()> + 'static) -> Result<()> {
    run_with_options(WindowOptions::default(), app)
}

pub fn run_with_options(
    options: WindowOptions,
    app: impl FnMut(&mut State) -> Result<()> + 'static,
) -> Result<()> {
    let event_loop = EventLoop::<State>::with_user_event()
        .build()
        .wrap_err("failed to create event loop")?;
    event_loop.set_control_flow(ControlFlow::Poll);

    #[cfg(target_arch = "wasm32")]
    {
        std::panic::set_hook(Box::new(console_error_panic_hook::hook));
        let _ = console_log::init_with_level(log::Level::Info);
    }

    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;

        let spurl = Spurl::new(options, app, event_loop.create_proxy());
        event_loop.spawn_app(spurl);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut spurl = Spurl::new(options, app);
        event_loop.run_app(&mut spurl).wrap_err("event loop failed")
    }
}

struct Spurl<App> {
    options: WindowOptions,
    app: App,
    state: Option<State>,
    #[cfg(target_arch = "wasm32")]
    proxy: winit::event_loop::EventLoopProxy<State>,
}

impl<App> Spurl<App> {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(options: WindowOptions, app: App) -> Self {
        Self {
            options,
            app,
            state: None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn new(
        options: WindowOptions,
        app: App,
        proxy: winit::event_loop::EventLoopProxy<State>,
    ) -> Self {
        if let Some(window) = web_sys::window() {
            if let Some(document) = window.document() {
                document.set_title(&options.title);
            }
        }
        
        Self {
            options,
            app,
            state: None,
            proxy,
        }
    }

    fn create_window(&self, event_loop: &ActiveEventLoop) -> Result<Arc<Window>> {
        #[cfg(not(target_arch = "wasm32"))]
        let attributes = self.options.attributes();

        #[cfg(target_arch = "wasm32")]
        let attributes = web_window_attributes(self.options.attributes());

        event_loop
            .create_window(attributes)
            .map(Arc::new)
            .map_err(|error| eyre!("failed to create window: {error}"))
    }
}

impl<App> ApplicationHandler<State> for Spurl<App>
where
    App: FnMut(&mut State) -> Result<()>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let window = match self.create_window(event_loop) {
            Ok(window) => window,
            Err(error) => return exit_with_error(event_loop, error),
        };

        #[cfg(not(target_arch = "wasm32"))]
        match pollster::block_on(State::new(window)) {
            Ok(state) => self.state = Some(state),
            Err(error) => exit_with_error(event_loop, error),
        }

        #[cfg(target_arch = "wasm32")]
        {
            let proxy = self.proxy.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match State::new(window).await {
                    Ok(state) => {
                        let _ = proxy.send_event(state);
                    }
                    Err(error) => log::error!("{error:?}"),
                }
            });
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, state: State) {
        state.window.request_redraw();
        self.state = Some(state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(state) = &mut self.state else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::CursorMoved { position, .. } => {
                state.frame.mouse_position = Some(position);
            }
            WindowEvent::Resized(size) => state.renderer.resize(size),
            WindowEvent::RedrawRequested => {
                if let Err(error) = (self.app)(state) {
                    exit_with_error(event_loop, error);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.window.request_redraw();
        }
    }
}

impl State {
    async fn new(window: Arc<Window>) -> Result<Self> {
        #[cfg(target_arch = "wasm32")]
        setup_resize_listener(Arc::clone(&window));

        let renderer = Renderer::new(Arc::clone(&window)).await?;
        let frame = Frame {
            clear_color: Color::BLACK,
            mouse_position: None,
            size: renderer.size(),
            window: Arc::clone(&window),
        };

        log_window(&window, &renderer);

        Ok(Self {
            window,
            renderer,
            frame,
        })
    }
}

fn log_window(window: &Window, renderer: &Renderer) {
    let size = window.inner_size();
    let adapter = renderer.adapter_info();

    log::info!(
        "window `{}`: {}x{} scale {:.2}",
        window.title(),
        size.width,
        size.height,
        window.scale_factor()
    );
    log::info!(
        "gpu `{}` {:?} {:?}",
        adapter.name,
        adapter.backend,
        adapter.device_type
    );
}

fn exit_with_error(event_loop: &ActiveEventLoop, error: eyre::Report) {
    log::error!("{error:?}");
    event_loop.exit();
}

#[cfg(target_arch = "wasm32")]
fn web_window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    use wasm_bindgen::JsCast;
    use winit::platform::web::WindowAttributesExtWebSys;

    let window = web_sys::window();
    let size = window.as_ref().map(web_viewport_size);
    let canvas = window
        .as_ref()
        .and_then(web_sys::Window::document)
        .and_then(|document| document.get_element_by_id("canvas"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());

    attributes
        .with_inner_size(
            size.map(Size::Logical)
                .unwrap_or(Size::Physical(PhysicalSize::new(960, 540))),
        )
        .with_canvas(canvas)
        .with_append(true)
}

#[cfg(target_arch = "wasm32")]
fn web_viewport_size(window: &web_sys::Window) -> winit::dpi::LogicalSize<f64> {
    let width = window
        .inner_width()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(960.0);
    let height = window
        .inner_height()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(540.0);

    winit::dpi::LogicalSize::new(width.max(1.0), height.max(1.0))
}

#[cfg(target_arch = "wasm32")]
fn setup_resize_listener(window: Arc<Window>) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let closure = Closure::wrap(Box::new(move || {
        let Some(web_window) = web_sys::window() else { return };
        let size = web_viewport_size(&web_window);
        let _ = window.request_inner_size(size);
    }) as Box<dyn FnMut()>);

    if let Some(web_window) = web_sys::window() {
        web_window
            .add_event_listener_with_callback("resize", closure.as_ref().unchecked_ref())
            .unwrap();
    }
    closure.forget();
}
