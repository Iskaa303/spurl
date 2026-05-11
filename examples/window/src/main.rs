use spurl::{Color, Frame, State, WindowOptions};

const BASE_TITLE: &str = "Spurl window";

#[spurl::main]
fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        color_eyre::install()?;
        env_logger::Builder::from_env(
            env_logger::Env::default().default_filter_or("info")
        ).init();
    }

    let window_options = WindowOptions::new(BASE_TITLE, 960, 540);

    spurl::run_with_options(window_options, run)?;

    Ok(())
}

pub fn run(state: &mut State) -> spurl::Result {
    state.draw(render)
}

fn render(frame: &mut Frame) {
    let (x, y) = frame.get_mouse_position_normalized().unwrap_or((0.0, 0.0));
    
    frame.clear(Color::rgb(x, y, 1.0 - x));

    let dynamic_title = format!("{} - mouse pos: {:.2}, {:.2}", BASE_TITLE, x, y);
    frame.set_title(&dynamic_title);
}