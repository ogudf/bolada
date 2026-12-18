mod audio;
mod base;
#[cfg(not(target_arch = "wasm32"))]
mod capture;
mod draw;
mod game;
mod gfx;
mod scene;

use audio::Audio;
use base::*;
use game::{DT, Game, Input};
use gfx::Gpu;
use scene::Screen;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Default)]
struct Controls {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    mouse: Vec2,
    left: bool,
    click: bool,
    right_click: bool,
}

struct App {
    backends: wgpu::Backends,
    window: Option<Arc<Window>>,
    /// Fica vazio até a GPU responder (na web isso é assíncrono).
    gpu: Rc<RefCell<Option<Gpu>>>,
    audio: Option<Audio>,
    muted: bool,
    keys: Controls,
    screen: Screen,
    game: Game,
    record: u32,
    new_record: bool,
    acc: f32,
    dash_queued: bool,
    last: Instant,
    start: Instant,
}

#[cfg(not(target_arch = "wasm32"))]
fn record_path() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let var = |k| std::env::var_os(k).map(PathBuf::from);
    let base = var("XDG_DATA_HOME")
        .or_else(|| var("APPDATA"))
        .or_else(|| var("HOME").map(|h| h.join(".local/share")))?;
    Some(base.join("bolada/recorde"))
}
#[cfg(not(target_arch = "wasm32"))]
fn load_record() -> u32 {
    record_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}
#[cfg(not(target_arch = "wasm32"))]
fn save_record(score: u32) {
    if let Some(p) = record_path() {
        let ok = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, score.to_string()));
        if let Err(e) = ok {
            log::warn!("não consegui salvar o recorde: {e}");
        }
    }
}
#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
#[cfg(target_arch = "wasm32")]
fn load_record() -> u32 {
    storage().and_then(|s| s.get_item("bolada.recorde").ok()?).and_then(|s| s.parse().ok()).unwrap_or(0)
}
#[cfg(target_arch = "wasm32")]
fn save_record(score: u32) {
    if let Some(s) = storage() {
        let _ = s.set_item("bolada.recorde", &score.to_string());
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("BOLADA");
        #[cfg(not(target_arch = "wasm32"))]
        let attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(game::W, game::H));
        #[cfg(target_arch = "wasm32")]
        let attrs = {
            use winit::platform::web::WindowAttributesExtWebSys;
            attrs.with_append(true)
        };
        let window = Arc::new(el.create_window(attrs).expect("criar a janela"));
        let mut desc = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(el.owned_display_handle()));
        desc.backends = self.backends;
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(window.clone()).expect("criar a superfície");
        let size = window.inner_size();
        let slot = self.gpu.clone();
        let init = async move {
            match Gpu::new(instance, Some(surface), (size.width, size.height)).await {
                Ok(g) => *slot.borrow_mut() = Some(g),
                Err(e) => panic!("{e}"),
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(init);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(init);
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else { return };
                if event.state == ElementState::Pressed {
                    self.wake_audio();
                    if !event.repeat {
                        self.keys.pressed.insert(k);
                    }
                    self.keys.held.insert(k);
                } else {
                    self.keys.held.remove(&k);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                if down {
                    self.wake_audio();
                }
                match button {
                    MouseButton::Left => {
                        self.keys.left = down;
                        self.keys.click |= down;
                    }
                    MouseButton::Right => self.keys.right_click |= down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.keys.mouse = vec2(position.x as f32, position.y as f32),
            // Sem foco não recebemos o "soltar": solta tudo e pausa.
            WindowEvent::Focused(false) => {
                self.keys.held.clear();
                self.keys.left = false;
                if self.screen == Screen::Playing {
                    self.screen = Screen::Paused;
                }
            }
            WindowEvent::RedrawRequested => self.frame(el),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

impl App {
    fn wake_audio(&mut self) {
        if self.audio.is_none() {
            self.audio = Audio::new();
            if let Some(a) = &self.audio {
                a.set_muted(self.muted);
            }
        }
    }

    fn play(&self, sounds: &[audio::Sfx]) {
        if let Some(a) = &self.audio {
            sounds.iter().for_each(|&s| a.play(s));
        }
    }

    fn frame(&mut self, el: &ActiveEventLoop) {
        let gpu = self.gpu.clone();
        let mut slot = gpu.borrow_mut();
        let (Some(gpu), Some(window)) = (slot.as_mut(), self.window.clone()) else { return };
        let size = window.inner_size();
        if (size.width, size.height) != gpu.size() {
            gpu.resize(size.width, size.height);
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();

        let (x, y, w, _) = gfx::letterbox(gpu.size());
        let mouse = (self.keys.mouse - vec2(x, y)) * (game::W / w);
        let pressed = std::mem::take(&mut self.keys.pressed);
        let click = std::mem::take(&mut self.keys.click);
        let right = std::mem::take(&mut self.keys.right_click);
        let hit = |k| pressed.contains(&k);
        let confirm = hit(KeyCode::Enter) || click;

        if hit(KeyCode::KeyM) {
            self.muted = !self.muted;
            if let Some(a) = &self.audio {
                a.set_muted(self.muted);
            }
        }
        if hit(KeyCode::KeyF) || hit(KeyCode::F11) {
            window.set_fullscreen(if window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) });
        }

        match self.screen {
            Screen::Title => {
                if confirm || hit(KeyCode::Space) {
                    self.restart();
                    self.screen = Screen::Playing;
                } else if hit(KeyCode::Escape) && cfg!(not(target_arch = "wasm32")) {
                    el.exit();
                }
            }
            Screen::Paused => {
                if hit(KeyCode::Escape) || hit(KeyCode::KeyP) || confirm {
                    self.screen = Screen::Playing;
                } else if hit(KeyCode::KeyQ) {
                    self.screen = Screen::Title;
                }
            }
            Screen::Playing if hit(KeyCode::Escape) || hit(KeyCode::KeyP) => self.screen = Screen::Paused,
            Screen::Playing => {
                if self.game.over {
                    if hit(KeyCode::KeyR) || hit(KeyCode::Enter) {
                        self.restart();
                    }
                } else if !self.game.choices.is_empty() {
                    let mut pick = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].iter().position(|&k| hit(k));
                    if click {
                        pick = (0..self.game.choices.len()).find(|&i| draw::card_rect(i).contains(mouse));
                    }
                    if let Some(i) = pick {
                        self.game.choose(i);
                        self.play(&self.game.sounds);
                    }
                }
                self.simulate(dt, mouse, hit(KeyCode::Space) || hit(KeyCode::ShiftLeft) || right);
            }
        }

        let time = self.start.elapsed().as_secs_f32();
        scene::compose(self.screen, &self.game, mouse, self.record, self.new_record, time, &gpu.backend);
        gpu.render();
    }

    fn restart(&mut self) {
        self.game = Game::new();
        self.new_record = false;
        self.acc = 0.0;
    }

    fn simulate(&mut self, dt: f32, mouse: Vec2, dash: bool) {
        self.dash_queued |= dash;
        let held = &self.keys.held;
        let down = |k: [KeyCode; 2]| k.iter().any(|k| held.contains(k)) as i32 as f32;
        let mut input = Input {
            dir: vec2(
                down([KeyCode::KeyD, KeyCode::ArrowRight]) - down([KeyCode::KeyA, KeyCode::ArrowLeft]),
                down([KeyCode::KeyS, KeyCode::ArrowDown]) - down([KeyCode::KeyW, KeyCode::ArrowUp]),
            ),
            aim: mouse,
            reel: self.keys.left || held.contains(&KeyCode::KeyJ),
            dash: false,
        };
        self.acc += dt;
        let mut played = Vec::new();
        while self.acc >= DT {
            self.acc -= DT;
            input.dash = std::mem::take(&mut self.dash_queued);
            self.game.update(input);
            for s in self.game.sounds.drain(..) {
                if !played.contains(&s) {
                    played.push(s);
                }
            }
        }
        self.play(&played);
        if self.game.over && self.game.score > self.record {
            self.record = self.game.score;
            self.new_record = true;
            save_record(self.record);
        }
    }
}

fn app(backends: wgpu::Backends) -> App {
    App {
        backends,
        window: None,
        gpu: Rc::default(),
        audio: None,
        muted: false,
        keys: Controls::default(),
        screen: Screen::Title,
        game: Game::new(),
        record: load_record(),
        new_record: false,
        acc: 0.0,
        dash_queued: false,
        last: Instant::now(),
        start: Instant::now(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("bolada=info"));
    let mut args = std::env::args().skip(1);
    let mut backends = wgpu::Backends::PRIMARY | wgpu::Backends::GL;
    let mut capture_dir = None;
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--backend", Some(v)) => {
                backends = match v.as_str() {
                    "vulkan" => wgpu::Backends::VULKAN,
                    "gl" | "opengl" => wgpu::Backends::GL,
                    "dx12" | "directx" => wgpu::Backends::DX12,
                    "metal" => wgpu::Backends::METAL,
                    _ => {
                        eprintln!("backend desconhecido: {v} (use vulkan, gl, dx12 ou metal)");
                        std::process::exit(2);
                    }
                }
            }
            ("--capture", Some(v)) => capture_dir = Some(v),
            _ => {
                eprintln!("uso: bolada [--backend vulkan|gl|dx12|metal] [--capture PASTA]");
                std::process::exit(2);
            }
        }
    }
    srand(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    if let Some(dir) = capture_dir {
        if let Err(e) = capture::run(backends, std::path::Path::new(&dir)) {
            eprintln!("captura falhou: {e}");
            std::process::exit(1);
        }
        return;
    }
    let el = EventLoop::new().expect("criar o laço de eventos");
    el.set_control_flow(winit::event_loop::ControlFlow::Poll);
    el.run_app(&mut app(backends)).expect("rodar o jogo");
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use winit::platform::web::EventLoopExtWebSys;
    console_error_panic_hook::set_once();
    let _ = console_log::init_with_level(log::Level::Info);
    srand(web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    let el = EventLoop::new().expect("criar o laço de eventos");
    el.spawn_app(app(wgpu::Backends::GL));
}
