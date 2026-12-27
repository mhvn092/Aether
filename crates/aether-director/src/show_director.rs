//! Narrative ShowDirector chapter arc + strict bar-dwell/mood-confirmation hysteresis
//! + zero-latency pre-warmed per-mood act queue for AETHER v6.2 (Pure Void + Real Eve Mocap).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use aether_audio::{Mood, Section};

use crate::scene_schema::{build_blueprint_from_cue, AetherSceneBlueprint, DirectorCue};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowChapter {
    Awakening,
    Rising,
    Climax,
    Sanctuary,
    Ascension,
}

impl ShowChapter {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShowChapter::Awakening => "AWAKENING",
            ShowChapter::Rising => "RISING",
            ShowChapter::Climax => "CLIMAX",
            ShowChapter::Sanctuary => "SANCTUARY",
            ShowChapter::Ascension => "ASCENSION",
        }
    }
}

pub fn all_moods() -> [Mood; 6] {
    [
        Mood::Melancholic,
        Mood::Ethereal,
        Mood::Hypnotic,
        Mood::Tension,
        Mood::Euphoric,
        Mood::Aggressive,
    ]
}

fn default_cues_for_mood(mood: Mood) -> Vec<AetherSceneBlueprint> {
    match mood {
        Mood::Melancholic => vec![build_blueprint_from_cue(&DirectorCue {
            name: "lunar_solitude".into(),
            description: "Cyber-porcelain Eve in Lunar Ice void portrait (50mm f/2.0)".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "native_cinema".into(),
            arch_style: "void".into(),
            accent_color: [0.52, 0.78, 1.0],
            camera_mode: "void_sculpture_3q".into(),
            fog_density: 0.015,
            ..Default::default()
        })],
        Mood::Ethereal => vec![build_blueprint_from_cue(&DirectorCue {
            name: "eve_void".into(),
            description: "Cyber-porcelain Eve in pure volumetric void".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "native_cinema".into(),
            arch_style: "void".into(),
            accent_color: [0.68, 0.84, 1.0],
            camera_mode: "void_low_dolly".into(),
            fog_density: 0.015,
            ..Default::default()
        })],
        Mood::Tension => vec![build_blueprint_from_cue(&DirectorCue {
            name: "kinetic_build".into(),
            description: "Liquid-silver Eve building energy inside amber void beams".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "liquid_silver".into(),
            arch_style: "void".into(),
            accent_color: [1.0, 0.56, 0.16],
            camera_mode: "void_orbit".into(),
            fog_density: 0.015,
            ..Default::default()
        })],
        Mood::Euphoric => vec![build_blueprint_from_cue(&DirectorCue {
            name: "amber_ascension".into(),
            description: "Cyber-porcelain Eve dancing in Molten Amber volumetric void".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "native_cinema".into(),
            arch_style: "void".into(),
            accent_color: [1.0, 0.48, 0.10],
            camera_mode: "void_wide".into(),
            fog_density: 0.015,
            ..Default::default()
        })],
        Mood::Aggressive => vec![build_blueprint_from_cue(&DirectorCue {
            name: "crimson_eclipse".into(),
            description: "Obsidian-chrome Eve framed by single thin eclipse ring & crimson beams".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "obsidian_chrome".into(),
            arch_style: "eclipse_ring".into(),
            accent_color: [1.0, 0.14, 0.08],
            camera_mode: "void_wide".into(),
            fog_density: 0.016,
            ..Default::default()
        })],
        Mood::Hypnotic => vec![build_blueprint_from_cue(&DirectorCue {
            name: "ethereal_ritual".into(),
            description: "Native-cinema Eve flowing through ritual mocap in silver mist".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "native_cinema".into(),
            arch_style: "void".into(),
            accent_color: [0.72, 0.86, 1.0],
            camera_mode: "void_orbit".into(),
            fog_density: 0.014,
            ..Default::default()
        })],
    }
}

pub struct MoodSceneCache {
    queues: Mutex<HashMap<Mood, VecDeque<AetherSceneBlueprint>>>,
}

impl MoodSceneCache {
    pub fn new() -> Arc<Self> {
        let mut map = HashMap::new();
        for mood in all_moods() {
            map.insert(mood, VecDeque::from(default_cues_for_mood(mood)));
        }
        Arc::new(Self {
            queues: Mutex::new(map),
        })
    }

    pub fn push(&self, mood: Mood, scene: AetherSceneBlueprint) {
        if let Ok(mut guard) = self.queues.lock() {
            let q = guard.entry(mood).or_default();
            if q.len() < 4 {
                q.push_back(scene);
            }
        }
    }

    pub fn pop_instant(&self, mood: Mood) -> AetherSceneBlueprint {
        if let Ok(mut guard) = self.queues.lock() {
            let q = guard.entry(mood).or_default();
            if let Some(scene) = q.pop_front() {
                if q.is_empty() {
                    for seed in default_cues_for_mood(mood) {
                        q.push_back(seed);
                    }
                }
                return scene;
            }
        }
        default_cues_for_mood(mood).into_iter().next().unwrap()
    }

    pub fn needing_refill(&self) -> Vec<Mood> {
        let mut out = Vec::new();
        if let Ok(guard) = self.queues.lock() {
            for mood in all_moods() {
                let len = guard.get(&mood).map_or(0, |q| q.len());
                if len < 2 {
                    out.push(mood);
                }
            }
        }
        out
    }
}

pub struct ShowDirector {
    pub chapter: ShowChapter,
    last_mood: Mood,
    last_section: Section,
    last_swap_bar: u32,
    pending_mood: Option<Mood>,
    pending_since_bar: u32,
    has_swapped: bool,
}

impl ShowDirector {
    pub fn new() -> Self {
        Self {
            chapter: ShowChapter::Awakening,
            last_mood: Mood::Ethereal,
            last_section: Section::Intro,
            last_swap_bar: 0,
            pending_mood: None,
            pending_since_bar: 0,
            has_swapped: false,
        }
    }

    pub fn on_frame(
        &mut self,
        mood: Mood,
        section: Section,
        bar_count: u32,
        pulse_activity: f32,
    ) -> Option<(ShowChapter, Mood)> {
        let is_ambient = pulse_activity < 0.28;
        let next_chapter = if is_ambient {
            if mood == Mood::Melancholic {
                ShowChapter::Sanctuary
            } else {
                ShowChapter::Awakening
            }
        } else {
            match (section, mood) {
                (Section::Break, Mood::Melancholic) => ShowChapter::Sanctuary,
                (Section::Drop, Mood::Euphoric) => ShowChapter::Ascension,
                (Section::Drop, _) => ShowChapter::Climax,
                (Section::Build, _) => ShowChapter::Rising,
                (Section::Intro, _) => ShowChapter::Awakening,
                (Section::Break, _) => ShowChapter::Sanctuary,
            }
        };

        let confirmed_mood = if mood != self.last_mood {
            match self.pending_mood {
                Some(pm) if pm == mood => bar_count >= self.pending_since_bar.saturating_add(2),
                _ => {
                    self.pending_mood = Some(mood);
                    self.pending_since_bar = bar_count;
                    false
                }
            }
        } else {
            self.pending_mood = None;
            false
        };

        let elapsed = bar_count.saturating_sub(self.last_swap_bar);
        let min_dwell = if is_ambient { 16 } else { 8 };
        let phrase_bars = if is_ambient { 32 } else { 16 };
        let phrase_elapsed = elapsed >= phrase_bars;

        let urgent_drop = !is_ambient
            && section == Section::Drop
            && self.last_section != Section::Drop
            && (!self.has_swapped || elapsed >= 4);

        let section_break = !is_ambient
            && section == Section::Break
            && self.last_section != Section::Break
            && elapsed >= min_dwell;

        let mood_swap = confirmed_mood && elapsed >= min_dwell;

        if urgent_drop || section_break || mood_swap || phrase_elapsed {
            self.chapter = next_chapter;
            self.last_mood = mood;
            self.last_section = section;
            self.last_swap_bar = bar_count;
            self.pending_mood = None;
            self.has_swapped = true;
            Some((self.chapter, mood))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_thrash_on_rapid_mood_flicker() {
        let mut sd = ShowDirector::new();
        assert_eq!(sd.on_frame(Mood::Melancholic, Section::Intro, 0, 0.5), None);
        assert_eq!(sd.on_frame(Mood::Euphoric, Section::Intro, 0, 0.5), None);
        assert_eq!(sd.on_frame(Mood::Tension, Section::Build, 2, 0.6), None);
        assert_eq!(sd.on_frame(Mood::Melancholic, Section::Break, 4, 0.5), None);
        assert_eq!(sd.on_frame(Mood::Tension, Section::Build, 6, 0.6), None);
        assert_eq!(
            sd.on_frame(Mood::Tension, Section::Build, 8, 0.6),
            Some((ShowChapter::Rising, Mood::Tension))
        );
        assert_eq!(sd.on_frame(Mood::Melancholic, Section::Break, 12, 0.5), None);
    }

    #[test]
    fn urgent_drop_triggers_after_4_bars() {
        let mut sd = ShowDirector::new();
        assert_eq!(
            sd.on_frame(Mood::Euphoric, Section::Drop, 4, 0.9),
            Some((ShowChapter::Ascension, Mood::Euphoric))
        );
        assert_eq!(sd.on_frame(Mood::Aggressive, Section::Drop, 6, 0.9), None);
    }

    #[test]
    fn ambient_music_holds_calm_32_bar_cadence() {
        let mut sd = ShowDirector::new();
        assert_eq!(sd.on_frame(Mood::Ethereal, Section::Drop, 16, 0.05), None);
        assert_eq!(
            sd.on_frame(Mood::Ethereal, Section::Drop, 32, 0.05),
            Some((ShowChapter::Awakening, Mood::Ethereal))
        );
    }

    #[test]
    fn cache_pre_seeds_eve_pure_void_mocap_cues() {
        let cache = MoodSceneCache::new();
        let first = cache.pop_instant(Mood::Euphoric);
        assert_eq!(first.hero.model, "eve");
        assert_eq!(first.hero.anim, "blendspace");
        assert_eq!(first.architecture.style, "void");
        assert_eq!(first.camera.mode, "void_wide");
        let second = cache.pop_instant(Mood::Melancholic);
        assert_eq!(second.hero.model, "eve");
        assert_eq!(second.camera.mode, "void_sculpture_3q");
    }
}
