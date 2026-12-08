//! IoC Container - Dependency Injection
//!
//! Wires up all dependencies following the Dependency Inversion Principle.
//! Inner layers define interfaces (ports), outer layers provide implementations.

use crate::application::dto::EngineConfig;
use crate::application::services::{ConfigService, ProcessorService};
use crate::application::use_cases::manage_shortcuts::ManageShortcutsUseCase;
use crate::domain::entities::input_method_config::InputMethodConfig;
use crate::domain::ports::input::{InputMethod, InputMethodId};
use crate::domain::ports::state::BufferManager;
use crate::domain::ports::transformation::{MarkTransformer, ToneTransformer};
use crate::domain::ports::validation::{LanguageDetector, SyllableValidator};
use crate::infrastructure::adapters::input::{TelexAdapter, VniAdapter};
use crate::infrastructure::adapters::state::MemoryBufferAdapter;
use crate::infrastructure::adapters::transformation::{
    VietnameseMarkAdapter, VietnameseToneAdapter,
};
use crate::infrastructure::adapters::validation::{
    LanguageDetectorAdapter, SyllableStructureValidator,
};
use std::sync::{Arc, Mutex};

/// IoC Container holding all dependencies
///
/// Follows the Dependency Inversion Principle:
/// - High-level modules depend on abstractions (traits)
/// - Low-level modules implement abstractions
/// - Container wires everything together
pub struct Container {
    config: Arc<Mutex<EngineConfig>>,
    config_service: Arc<ConfigService>,
    processor_service: Arc<Mutex<ProcessorService>>,
    shortcut_manager: Arc<Mutex<ManageShortcutsUseCase>>,
    /// Cached data-driven InputMethodConfig loaded via ime_load_input_config_v2 (T6.2)
    input_method_config: Mutex<Option<InputMethodConfig>>,
}

impl Container {
    /// Create new container with default configuration
    pub fn new() -> Self {
        Self::with_config(EngineConfig::default())
    }

    /// Create container with custom configuration
    pub fn with_config(config: EngineConfig) -> Self {
        let config = Arc::new(Mutex::new(config));
        let config_service = Arc::new(ConfigService::new());

        // Create processor service with all dependencies
        let processor_service = Self::create_processor_service(config.clone());

        // Create shortcut manager
        let shortcut_manager = Arc::new(Mutex::new(ManageShortcutsUseCase::new()));

        Self {
            config,
            config_service,
            processor_service: Arc::new(Mutex::new(processor_service)),
            shortcut_manager,
            input_method_config: Mutex::new(None),
        }
    }

    /// Create ProcessorService with all wired dependencies
    fn create_processor_service(config: Arc<Mutex<EngineConfig>>) -> ProcessorService {
        let config_snapshot = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
        ProcessorService::new(
            Self::create_input_method(&config),
            Self::create_syllable_validator(),
            Self::create_tone_transformer(),
            Self::create_mark_transformer(),
            Self::create_buffer_manager(),
            Self::create_language_detector(),
            &config_snapshot,
        )
    }

    /// Create input method based on configuration
    fn create_input_method(config: &Arc<Mutex<EngineConfig>>) -> Box<dyn InputMethod> {
        let method_id = config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .input_method;
        match method_id {
            InputMethodId::Telex => Box::new(TelexAdapter::new()),
            InputMethodId::Vni => Box::new(VniAdapter::new()),
            InputMethodId::Plain => Box::new(TelexAdapter::new()), // Fallback to Telex
        }
    }

    /// Create syllable validator (PAD/NA/PAC structure-based)
    fn create_syllable_validator() -> Box<dyn SyllableValidator> {
        Box::new(SyllableStructureValidator::new())
    }

    /// Create language detector
    fn create_language_detector() -> Box<dyn LanguageDetector> {
        Box::new(LanguageDetectorAdapter::new())
    }

    /// Create tone transformer
    fn create_tone_transformer() -> Box<dyn ToneTransformer> {
        Box::new(VietnameseToneAdapter::new(
            crate::domain::ports::transformation::ToneStrategy::default(),
        ))
    }

    /// Create mark transformer
    fn create_mark_transformer() -> Box<dyn MarkTransformer> {
        Box::new(VietnameseMarkAdapter::new())
    }

    /// Create buffer manager (in-memory)
    fn create_buffer_manager() -> Box<dyn BufferManager> {
        Box::new(MemoryBufferAdapter::new())
    }

    /// Get config service
    pub fn config_service(&self) -> Arc<ConfigService> {
        self.config_service.clone()
    }

    /// Get processor service
    pub fn processor_service(&self) -> Arc<Mutex<ProcessorService>> {
        self.processor_service.clone()
    }

    /// Get shortcut manager
    pub fn shortcut_manager(&self) -> Arc<Mutex<ManageShortcutsUseCase>> {
        self.shortcut_manager.clone()
    }

    /// Update configuration in place (preserves typing buffer and shortcuts)
    pub fn update_config(&mut self, new_config: EngineConfig) {
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = new_config.clone();
        let mut processor = self
            .processor_service
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        processor.apply_config(&new_config);
    }

    /// Get current configuration
    pub fn get_config(&self) -> EngineConfig {
        self.config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Load data-driven InputMethodConfig (T6.2)
    ///
    /// Updates the engine's input method selection from the config's `name` field
    /// ("telex" → Telex, "vni" → Vni) and caches the full config for future use.
    ///
    /// Based on KieuGo.ini pattern.
    pub fn load_input_config(&mut self, config: InputMethodConfig) {
        // Derive method_id from config name and update EngineConfig
        let method_id = match config.method_id() {
            1 => InputMethodId::Vni,
            _ => InputMethodId::Telex,
        };
        let mut engine_config = self.get_config();
        engine_config.input_method = method_id;
        self.update_config(engine_config);

        // Cache the full config
        *self
            .input_method_config
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(config);
    }

    /// Get the last loaded InputMethodConfig (T6.2)
    pub fn get_input_method_config(&self) -> Option<InputMethodConfig> {
        self.input_method_config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the current displayed buffer as a Vec<char>.
    pub fn get_buffer_chars(&self) -> Vec<char> {
        if let Ok(svc) = self.processor_service.lock() {
            svc.get_raw_buffer()
        } else {
            Vec::new()
        }
    }

    /// Parse a Vietnamese word back into the engine buffer.
    pub fn restore_word(&mut self, word: &str) {
        if let Ok(mut svc) = self.processor_service.lock() {
            svc.restore_word_to_buffer(word);
        }
    }
}

impl Default for Container {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ports::input::InputMethodId;

    #[test]
    fn test_container_new() {
        let container = Container::new();
        let config = container.get_config();
        assert_eq!(config.input_method, InputMethodId::Telex);
    }

    #[test]
    fn test_container_with_custom_config() {
        let custom_config = EngineConfig {
            input_method: InputMethodId::Vni,
            tone_strategy: crate::domain::ports::transformation::ToneStrategy::default(),
            enabled: true,
            smart_mode: false,
            spell_check: true,
            auto_correct: false,
            max_history_size: 100,
            buffer_timeout_ms: 1000,
            use_modern_tone_placement: false,
            enable_shortcuts: true,
            instant_restore_enabled: true,
            english_priority_enabled: false,
            esc_restore_enabled: false,
            bracket_shortcuts_enabled: false,
            foreign_consonants_enabled: false,
            auto_capitalise_enabled: false,
            word_history_enabled: false,
            free_tone_enabled: false,
            skip_w_shortcut: false,
            output_encoding: 0,
        };

        let container = Container::with_config(custom_config.clone());
        let config = container.get_config();

        assert_eq!(config.input_method, InputMethodId::Vni);
        assert!(!config.smart_mode);
    }

    #[test]
    fn test_container_update_config() {
        let mut container = Container::new();

        let new_config = EngineConfig {
            input_method: InputMethodId::Vni,
            tone_strategy: crate::domain::ports::transformation::ToneStrategy::default(),
            enabled: true,
            smart_mode: false,
            spell_check: true,
            auto_correct: false,
            max_history_size: 100,
            buffer_timeout_ms: 1000,
            use_modern_tone_placement: true,
            enable_shortcuts: true,
            instant_restore_enabled: true,
            english_priority_enabled: false,
            esc_restore_enabled: false,
            bracket_shortcuts_enabled: false,
            foreign_consonants_enabled: false,
            auto_capitalise_enabled: false,
            word_history_enabled: false,
            free_tone_enabled: false,
            skip_w_shortcut: false,
            output_encoding: 0,
        };

        container.update_config(new_config.clone());
        let config = container.get_config();

        assert_eq!(config.input_method, InputMethodId::Vni);
    }

    #[test]
    fn test_container_provides_config_service() {
        let container = Container::new();
        let _config_service = container.config_service();
        let config = container.get_config();
        assert_eq!(config.input_method, InputMethodId::Telex);
    }

    #[test]
    fn test_container_provides_processor_service() {
        let container = Container::new();
        let processor_service = container.processor_service();
        assert!(processor_service.lock().is_ok());
    }

    #[test]
    fn test_container_default() {
        let container = Container::default();
        let config = container.get_config();
        assert_eq!(config.input_method, InputMethodId::Telex);
    }

    #[test]
    fn test_container_integration() {
        // Test full integration: config -> services -> use cases
        let container = Container::new();
        let processor = container.processor_service();
        let locked = processor.lock().unwrap();

        // Verify processor service is properly wired
        // (ProcessorService has internal use cases that should be accessible)
        drop(locked); // Release lock
        assert!(processor.lock().is_ok());
    }
}
