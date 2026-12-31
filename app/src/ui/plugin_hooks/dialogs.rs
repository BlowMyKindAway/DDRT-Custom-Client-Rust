//! The dialogs of the plugins, from the lowest to the topmost. Drawing them, Escape and what keeps typing from the
//! message box all read this one list, so a dialog in it has all three.

use super::super::Root;
use super::{
    better_image_editor, better_sessions, clip_upload, command_palette, custom_folder_icons,
    custom_user_colors, decode_base64, decor, draft_navigator, duplicate_category, edit_users,
    expression_manager, friendship_ranks, ghosted, gif_collections, gif_maker, hide_servers,
    in_role, invisible_chat, keyboard_navigation, login_with_qr, message_logger,
    message_logger_enhanced, message_tags, new_plugins_manager, passcode_lock, permissions_viewer,
    profile_sets, quoter, remix_revived, review_db, scheduled_messages, screen_recorder,
    sekai_stickers, send_timestamps, server_info, song_spotlight, timezones, translate, userpfp,
    view_raw, voice_channel_log, voice_message_transcriber, voice_messages, zip_preview,
};
use gpui::{AnyElement, Context, Window};

struct Dialog {
    /// The plugin it belongs to.
    id: &'static str,
    open: fn(&Root) -> bool,
    /// Closes what the dialog shows on top: a question or a page of its own first, then the dialog.
    close: fn(&mut Root, &mut Window, &mut Context<Root>),
    draw: fn(&mut Root, &mut Window, &mut Context<Root>) -> Vec<AnyElement>,
}

/// The dialogs drawn among those of the app.
static PAGE: &[Dialog] = &[
    Dialog {
        id: "SendTimestamps",
        open: |_| send_timestamps::is_open(),
        close: |_, _, _| send_timestamps::close(),
        draw: |root, _, cx| Vec::from_iter(root.send_timestamps_modal(cx)),
    },
    Dialog {
        id: "ServerInfo",
        open: |_| server_info::is_open(),
        close: |root, _, cx| root.server_info_close(cx),
        draw: |root, _, cx| Vec::from_iter(root.server_info_layer(cx)),
    },
    Dialog {
        id: "MessageTags",
        open: |_| message_tags::is_open(),
        close: |root, _, cx| root.close_tag_dialog(cx),
        draw: |root, window, cx| Vec::from_iter(root.message_tags_dialog(window, cx)),
    },
    Dialog {
        id: "VoiceMessages",
        open: |_| voice_messages::is_open(),
        close: |root, _, cx| root.voice_messages_close(cx),
        draw: |root, _, cx| Vec::from_iter(root.voice_messages_dialog(cx)),
    },
    Dialog {
        id: "ClipUpload",
        open: |_| clip_upload::is_open(),
        close: |root, _, cx| root.clip_upload_close(cx),
        draw: |root, _, cx| Vec::from_iter(root.clip_upload_dialog(cx)),
    },
    Dialog {
        id: "ScreenRecorder",
        open: |_| screen_recorder::is_open(),
        close: |_, _, _| screen_recorder::close(),
        draw: |root, _, cx| Vec::from_iter(root.screen_recorder_dialog(cx)),
    },
    Dialog {
        id: "HideServers",
        open: |_| hide_servers::is_open(),
        close: |_, _, _| hide_servers::close(),
        draw: |root, _, cx| Vec::from_iter(root.hidden_servers_dialog(cx)),
    },
    Dialog {
        id: "DraftNavigator",
        open: |_| draft_navigator::is_open(),
        close: |_, _, _| draft_navigator::close(),
        draw: |root, _, cx| Vec::from_iter(root.draft_navigator_layer(cx)),
    },
    Dialog {
        id: "ScheduledMessages",
        open: |_| scheduled_messages::is_open(),
        close: |_, _, _| scheduled_messages::close_modals(),
        draw: |root, _, cx| Vec::from_iter(root.scheduled_messages_layer(cx)),
    },
    Dialog {
        id: "CommandPalette",
        open: |_| command_palette::is_open(),
        close: |_, _, _| command_palette::close_modal(),
        draw: |root, _, cx| Vec::from_iter(root.command_palette_layer(cx)),
    },
    Dialog {
        id: "KeyboardNavigation",
        open: |_| keyboard_navigation::is_open(),
        close: |_, _, _| {
            keyboard_navigation::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.keyboard_navigation_layer(cx)),
    },
    Dialog {
        id: "GifCollections",
        open: |_| gif_collections::is_open(),
        close: |_, _, _| {
            gif_collections::close_modal();
        },
        draw: |root, window, cx| Vec::from_iter(root.gif_collections_dialog(window, cx)),
    },
    Dialog {
        id: "DecodeBase64",
        open: |_| decode_base64::is_open(),
        close: |_, _, _| {
            decode_base64::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.decode_base64_dialog(cx)),
    },
    Dialog {
        id: "ViewRaw",
        open: |_| view_raw::is_open(),
        close: |_, _, _| {
            view_raw::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.view_raw_dialog(cx)),
    },
    Dialog {
        id: "InRole",
        open: |_| in_role::is_open(),
        close: |_, _, _| {
            in_role::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.in_role_modal(cx)),
    },
    Dialog {
        id: "Ghosted",
        open: |_| ghosted::is_open(),
        close: |_, _, _| {
            ghosted::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.ghosted_dialog(cx)),
    },
    Dialog {
        id: "VoiceChannelLog",
        open: |_| voice_channel_log::is_open(),
        close: |_, _, _| {
            voice_channel_log::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.voice_channel_log_dialog(cx)),
    },
    Dialog {
        id: "CustomUserColors",
        open: |_| custom_user_colors::is_open(),
        close: |_, _, _| {
            custom_user_colors::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.custom_user_colors_dialog(cx)),
    },
    Dialog {
        id: "DuplicateCategory",
        open: |_| duplicate_category::is_open(),
        close: |_, _, _| {
            duplicate_category::close();
        },
        draw: |root, _, cx| Vec::from_iter(root.duplicate_category_dialog(cx)),
    },
    Dialog {
        id: "EditUsers",
        open: |_| edit_users::is_open(),
        close: |_, _, _| {
            edit_users::close();
        },
        draw: |root, window, cx| Vec::from_iter(root.edit_user_dialog(window, cx)),
    },
    Dialog {
        id: "Quoter",
        open: |_| quoter::is_open(),
        close: |_, _, cx| Root::quoter_close(cx),
        draw: |root, window, cx| Vec::from_iter(root.quoter_dialog(window, cx)),
    },
    Dialog {
        id: "GifMaker",
        open: |_| gif_maker::is_open(),
        close: |_, _, cx| Root::gif_maker_close(cx),
        draw: |root, window, cx| Vec::from_iter(root.gif_maker_dialog(window, cx)),
    },
    Dialog {
        id: "UserPFP",
        open: |_| userpfp::is_open(),
        close: |root, _, cx| root.userpfp_close(cx),
        draw: |root, window, cx| Vec::from_iter(root.userpfp_dialog(window, cx)),
    },
    Dialog {
        id: "Decor",
        open: |_| decor::is_open(),
        close: |root, _, cx| root.decor_close(cx),
        draw: |root, window, cx| Vec::from_iter(root.decor_dialog(window, cx)),
    },
    Dialog {
        id: "VoiceMessageTranscriber",
        open: |_| voice_message_transcriber::is_open(),
        close: |_, _, _| voice_message_transcriber::close(),
        draw: |root, window, cx| Vec::from_iter(root.transcriber_layer(window, cx)),
    },
    Dialog {
        id: "ZipPreview",
        open: |_| zip_preview::is_open(),
        close: |_, _, _| zip_preview::close(),
        draw: |root, window, cx| Vec::from_iter(root.zip_preview_dialog(window, cx)),
    },
    Dialog {
        id: "PermissionsViewer",
        open: |_| permissions_viewer::is_open(),
        close: |root, _, cx| root.permissions_viewer_close(cx),
        draw: |root, window, cx| Vec::from_iter(root.permissions_viewer_dialog(window, cx)),
    },
    Dialog {
        id: "MessageLogger",
        open: |_| message_logger::is_open(),
        close: |_, _, _| message_logger::close(),
        draw: |root, _, cx| Vec::from_iter(root.message_logger_dialog(cx)),
    },
    Dialog {
        id: "MessageLoggerEnhanced",
        open: |_| message_logger_enhanced::is_open(),
        close: |_, _, _| message_logger_enhanced::close(),
        draw: |root, _, cx| root.message_logger_enhanced_dialog(cx),
    },
    Dialog {
        id: "ExpressionCloner",
        open: |_| expression_manager::is_open(),
        close: |_, _, _| expression_manager::close(),
        draw: |root, _, cx| Vec::from_iter(root.expression_manager_dialogs(cx)),
    },
    Dialog {
        id: "LoginWithQR",
        open: |_| login_with_qr::is_open(),
        close: |root, _, cx| root.close_qr_modal(cx),
        draw: |root, window, cx| Vec::from_iter(root.login_with_qr_dialog(window, cx)),
    },
    Dialog {
        id: "SekaiStickers",
        open: |_| sekai_stickers::is_open(),
        close: |_, _, _| sekai_stickers::close(),
        draw: |root, window, cx| Vec::from_iter(root.sekai_stickers_dialog(window, cx)),
    },
    Dialog {
        id: "SongSpotlight",
        open: |_| song_spotlight::is_open(),
        close: |_, _, _| song_spotlight::close(),
        draw: |root, window, cx| Vec::from_iter(root.song_spotlight_dialog(window, cx)),
    },
    Dialog {
        id: "BetterImageEditor",
        open: |_| better_image_editor::is_open(),
        close: |_, _, _| better_image_editor::close(),
        draw: |root, window, cx| Vec::from_iter(root.better_image_editor_dialog(window, cx)),
    },
    Dialog {
        id: "RemixRevived",
        open: |_| remix_revived::is_open(),
        close: |_, _, _| remix_revived::close(),
        draw: |root, window, cx| Vec::from_iter(root.remix_revived_dialog(window, cx)),
    },
];

/// The dialogs drawn over everything of the app.
static TOP: &[Dialog] = &[
    Dialog {
        id: "FriendshipRanks",
        open: friendship_ranks::is_open,
        close: |root, _, _| root.plugin_friendship_rank_modal = None,
        draw: |root, _, cx| Vec::from_iter(root.friendship_rank_modal_layer(cx)),
    },
    Dialog {
        id: "BetterSessions",
        open: |_| better_sessions::is_open(),
        close: |_, _, _| {
            better_sessions::close_rename();
        },
        draw: |root, _, cx| Vec::from_iter(root.better_sessions_modal(cx)),
    },
    Dialog {
        id: "PasscodeLock",
        open: passcode_lock::is_open,
        close: |root, window, cx| {
            root.passcode_escape(window, cx);
        },
        draw: |root, _, cx| Vec::from_iter(root.passcode_dialog(cx)),
    },
    Dialog {
        id: "CustomFolderIcons",
        open: |_| custom_folder_icons::is_open(),
        close: |_, _, _| {
            custom_folder_icons::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.custom_folder_icon_modal(cx)),
    },
    Dialog {
        id: "NewPluginsManager",
        open: |_| new_plugins_manager::is_open(),
        close: |_, _, _| {
            new_plugins_manager::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.new_plugins_modal(cx)),
    },
    Dialog {
        id: "ProfileSets",
        open: |_| profile_sets::is_open(),
        close: |_, _, _| {
            profile_sets::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.profile_sets_modal(cx)),
    },
    Dialog {
        id: "InvisibleChat",
        open: |_| invisible_chat::is_open(),
        close: |_, _, _| {
            invisible_chat::close_modals();
        },
        draw: |root, _, cx| Vec::from_iter(root.invisible_chat_modals(cx)),
    },
    Dialog {
        id: "Timezones",
        open: |_| timezones::is_open(),
        close: |_, _, _| {
            timezones::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.timezones_modal(cx)),
    },
    Dialog {
        id: "Translate",
        open: |_| translate::is_open(),
        close: |_, _, _| {
            translate::close_modal();
        },
        draw: |root, _, cx| Vec::from_iter(root.translate_modal(cx)),
    },
    Dialog {
        id: "ReviewDB",
        open: |_| review_db::is_open(),
        close: |_, _, _| {
            review_db::close();
        },
        draw: |root, window, cx| Vec::from_iter(root.review_db_modal(window, cx)),
    },
];

/// What the last frame showed of the dialogs, each by its place in [`all`].
#[derive(Default)]
pub(in crate::ui) struct Shown {
    /// Open, but nothing of it was drawn (its plugin is off, its message is gone): a bit for each. Such a dialog takes
    /// no keys.
    empty: u64,
    /// The dialogs on screen, each with the number of other layers that were open under it.
    under: Vec<(usize, usize)>,
}

const _: () = assert!(PAGE.len() + TOP.len() <= u64::BITS as usize);

fn all() -> impl Iterator<Item = (usize, &'static Dialog)> {
    PAGE.iter().chain(TOP).enumerate()
}

impl Root {
    fn open_plugin_dialogs(&self) -> impl Iterator<Item = (usize, &'static Dialog)> {
        all().filter(move |(index, dialog)| {
            self.plugin_dialogs.empty & (1u64 << index) == 0 && (dialog.open)(self)
        })
    }

    pub(in crate::ui) fn plugin_dialog_count(&self) -> usize {
        self.open_plugin_dialogs().count()
    }

    pub(in crate::ui) fn plugin_dialog_names(&self) -> impl Iterator<Item = &'static str> {
        self.open_plugin_dialogs().map(|(_, dialog)| dialog.id)
    }

    pub(in crate::ui) fn page_plugin_dialogs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.draw_plugin_dialogs(PAGE, 0, window, cx)
    }

    pub(in crate::ui) fn top_plugin_dialogs(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.draw_plugin_dialogs(TOP, PAGE.len(), window, cx)
    }

    fn draw_plugin_dialogs(
        &mut self,
        dialogs: &'static [Dialog],
        first: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut drawn = Vec::new();
        let others = self.layers_beside_plugin_dialogs();
        let empty_before = self.plugin_dialogs.empty;
        for (index, dialog) in (first..).zip(dialogs) {
            // Closed ones too: some do work of their own here on every frame.
            let parts = (dialog.draw)(self, window, cx);
            let open = (dialog.open)(self);
            let shown = &mut self.plugin_dialogs;
            if open && parts.is_empty() {
                shown.empty |= 1u64 << index;
            } else {
                shown.empty &= !(1u64 << index);
            }
            let known = shown.under.iter().position(|(at, _)| *at == index);
            match (known, open && !parts.is_empty()) {
                (Some(known), true) => shown.under[known].1 = shown.under[known].1.min(others),
                (Some(known), false) => {
                    shown.under.remove(known);
                }
                (None, true) => shown.under.push((index, others)),
                (None, false) => {}
            }
            drawn.extend(parts);
        }
        if self.plugin_dialogs.empty != empty_before {
            // The focus was settled before this frame knew it.
            cx.defer_in(window, |_, _, cx| cx.notify());
        }
        drawn
    }

    fn layers_beside_plugin_dialogs(&self) -> usize {
        (self.layer_count() + self.open_layers().len()).saturating_sub(self.plugin_dialog_count())
    }

    /// Escape closes the topmost dialog, unless a menu or popout has opened over it.
    pub(in crate::ui) fn plugin_dialog_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((index, dialog)) = self.open_plugin_dialogs().last() else {
            return false;
        };
        let under = self
            .plugin_dialogs
            .under
            .iter()
            .find(|(at, _)| *at == index);
        if under.is_some_and(|(_, under)| self.layers_beside_plugin_dialogs() > *under) {
            return false;
        }
        (dialog.close)(self, window, cx);
        cx.notify();
        true
    }
}
