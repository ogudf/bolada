//! Monta um quadro completo a partir do estado do jogo.
use crate::base::*;
use crate::draw;
use crate::game::Game;
use crate::gfx::set_jitter;

#[derive(PartialEq, Clone, Copy)]
pub enum Screen {
    Title,
    Playing,
    Paused,
}

pub fn compose(screen: Screen, game: &Game, mouse: Vec2, record: u32, new_record: bool, time: f32, backend: &str) {
    let shake = if screen == Screen::Playing { game.shake } else { 0.0 };
    set_jitter(vec2(gen_range(-shake, shake + 0.001), gen_range(-shake, shake + 0.001)));
    draw::arena(game);
    if screen != Screen::Title {
        draw::world(game, mouse);
    }
    set_jitter(Vec2::ZERO);
    match screen {
        Screen::Title => draw::title(record, time, backend),
        Screen::Paused => {
            draw::hud(game, record);
            draw::pause();
        }
        Screen::Playing => {
            draw::hud(game, record);
            if game.over {
                draw::game_over(game, new_record);
            } else if !game.choices.is_empty() {
                draw::upgrades(game, mouse);
            }
        }
    }
}
