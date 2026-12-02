//! Ein Editor ohne Fenster auf gegebenen Parametern (für Tests und die Vorschau).
use ergr_plugin::core::ClearFlag;
use ergr_plugin::editor::ErgrEditor;
use ergr_plugin::mailbox::Mailbox;
use ergr_plugin::params::ErgrParams;
use ergr_plugin::scope::ScopeRing;
use nice_plug::context::gui::AsyncExecutor;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

pub fn test_editor(params: Arc<ErgrParams>) -> ErgrEditor {
    test_editor_with_mailbox(params, Arc::new(Mailbox::new()))
}

/// Mit eigenem Briefkasten, damit ein Test den Ladezustand der Quelle ändern kann.
pub fn test_editor_with_mailbox(params: Arc<ErgrParams>, mailbox: Arc<Mailbox>) -> ErgrEditor {
    ErgrEditor::new(
        params,
        mailbox,
        None,
        Arc::new(AtomicU64::new(0)),
        AsyncExecutor::new(Arc::new(|_| {}), Arc::new(|_| {})),
        ClearFlag::default(),
        Arc::new(ScopeRing::new()),
    )
}
