// Main game instruction modules
pub mod start_game;
pub mod submit_guess;
pub mod update_player_stats;

pub mod reset_session;

// Scoring and word selection

pub mod scoring;
pub mod word_selection;

// Re-export all public functions for easy access
pub use start_game::*;
pub use submit_guess::*;
pub use update_player_stats::*;

pub use reset_session::*;

// Re-export scoring and word selection functions

pub use scoring::{calculate_final_score, evaluate_guess};
pub use word_selection::get_word_by_index;
