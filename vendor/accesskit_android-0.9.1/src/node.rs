// Copyright 2025 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

// Derived from Chromium's accessibility abstraction.
// Copyright 2018 The Chromium Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE.chromium file.

use accesskit::{Action, Live, Role, Toggled};
use accesskit_consumer::NodeRef;
use jni::{JNIEnv, objects::JObject, sys::jint};

use crate::{
    clip::clipped,
    filters::{CLIP, filter},
    util::*,
};

pub(crate) fn add_action(env: &mut JNIEnv, node_info: &JObject, action: jint) {
    // Note: We're using the deprecated addAction signature.
    // But this one is much easier to call from JNI since it uses
    // a simple integer constant. Revisit if Android ever gets strict
    // about prohibiting deprecated methods for applications targeting
    // newer SDKs.
    env.call_method(node_info, "addAction", "(I)V", &[action.into()])
        .unwrap();
}

pub(crate) struct NodeWrapper<'a>(pub(crate) &'a NodeRef<'a>);

impl NodeWrapper<'_> {
    fn is_editable(&self) -> bool {
        self.0.is_text_input() && !self.0.is_read_only()
    }

    fn is_enabled(&self) -> bool {
        !self.0.is_disabled()
    }

    fn is_focusable(&self) -> bool {
        self.0.is_focusable(&filter) && self.0.role() != Role::ScrollView
    }

    fn is_focused(&self) -> bool {
        self.0.is_focused()
    }

    fn is_password(&self) -> bool {
        self.0.is_password_input()
    }

    fn is_checkable(&self) -> bool {
        self.0.toggled().is_some()
    }

    fn is_checked(&self) -> bool {
        match self.0.toggled().unwrap() {
            Toggled::False => false,
            Toggled::True => true,
            Toggled::Mixed => true,
        }
    }

    fn is_scrollable(&self) -> bool {
        self.0.supports_action(Action::ScrollDown, &filter)
            || self.0.supports_action(Action::ScrollLeft, &filter)
            || self.0.supports_action(Action::ScrollRight, &filter)
            || self.0.supports_action(Action::ScrollUp, &filter)
    }

    fn is_selected(&self) -> bool {
        self.0.is_selected().unwrap_or(false)
    }

    pub(crate) fn range(&self) -> Option<Range> {
        Range::from_node(self.0)
    }

    fn supports_set_progress(&self) -> bool {
        self.range().is_some() && self.0.supports_action(Action::SetValue, &filter)
    }

    fn is_range_control(&self) -> bool {
        self.0.supports_increment(&filter) || self.0.supports_decrement(&filter)
    }

    pub(crate) fn content_description(&self) -> Option<String> {
        if self.0.label_comes_from_value() {
            self.0.value()
        } else {
            self.0.label()
        }
    }

    fn url(&self) -> Option<&str> {
        if self.0.supports_url() || self.0.role() == Role::Image {
            self.0.url()
        } else {
            None
        }
    }

    pub(crate) fn text(&self) -> Option<String> {
        if !self.0.label_comes_from_value() {
            if let Some(value) = self.0.value() {
                return Some(value);
            }
        }
        self.0
            .supports_text_ranges()
            .then(|| self.0.document_range().text())
    }

    pub(crate) fn text_selection(&self) -> Option<(usize, usize)> {
        if !self.is_focused() {
            return None;
        }
        self.0.text_selection().map(|range| {
            (
                range.start().to_global_utf16_index(),
                range.end().to_global_utf16_index(),
            )
        })
    }

    fn class_name(&self) -> &str {
        match self.0.role() {
            Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput => "android.widget.EditText",
            Role::Slider => "android.widget.SeekBar",
            Role::ColorWell
            | Role::ComboBox
            | Role::EditableComboBox
            | Role::DateInput
            | Role::DateTimeInput
            | Role::WeekInput
            | Role::MonthInput
            | Role::TimeInput => "android.widget.Spinner",
            Role::Button => {
                if self.0.supports_toggle() {
                    "android.widget.ToggleButton"
                } else {
                    "android.widget.Button"
                }
            }
            Role::PdfActionableHighlight => "android.widget.Button",
            Role::CheckBox => "android.widget.CheckBox",
            Role::RadioButton => "android.widget.RadioButton",
            Role::RadioGroup => "android.widget.RadioGroup",
            // Plenty Core's second change: a switch is Android's Switch, as TalkBack names it, not a toggle
            // button (checkable buttons, a chosen chip, stay ToggleButton)
            Role::Switch => "android.widget.Switch",
            Role::Canvas | Role::Image | Role::SvgRoot => "android.widget.ImageView",
            Role::Meter | Role::ProgressIndicator => "android.widget.ProgressBar",
            Role::TabList => "android.widget.TabWidget",
            Role::Grid | Role::Table | Role::TreeGrid => "android.widget.GridView",
            Role::DescriptionList | Role::List | Role::ListBox | Role::ScrollView => {
                "android.widget.ListView"
            }
            Role::Dialog => "android.app.Dialog",
            Role::RootWebArea => "android.webkit.WebView",
            Role::MenuItem | Role::MenuItemCheckBox | Role::MenuItemRadio => {
                "android.view.MenuItem"
            }
            Role::Label => "android.widget.TextView",
            _ => "android.view.View",
        }
    }

    pub(crate) fn scroll_x(&self) -> Option<jint> {
        self.0
            .scroll_x()
            .map(|value| (value - self.0.scroll_x_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn max_scroll_x(&self) -> Option<jint> {
        self.0
            .scroll_x_max()
            .map(|value| (value - self.0.scroll_x_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn scroll_y(&self) -> Option<jint> {
        self.0
            .scroll_y()
            .map(|value| (value - self.0.scroll_y_min().unwrap_or(0.0)) as jint)
    }

    pub(crate) fn max_scroll_y(&self) -> Option<jint> {
        self.0
            .scroll_y_max()
            .map(|value| (value - self.0.scroll_y_min().unwrap_or(0.0)) as jint)
    }

    /// The node's box and the part of it that shows (Plenty Core 0.34.7, `crate::clip`): trimmed to every
    /// `plenty-clip` scroller it's in; the part is `None` when it's scrolled right out of one.
    fn shown_box(&self) -> Option<(accesskit::Rect, Option<accesskit::Rect>)> {
        let rect = self.0.bounding_box()?;
        let mut clips = Vec::new();
        let mut at = self.0.parent();
        while let Some(n) = at {
            if n.author_id() == Some(CLIP) {
                if let Some(b) = n.bounding_box() {
                    clips.push((b.x0, b.y0, b.x1, b.y1));
                }
            }
            at = n.parent();
        }
        let shown = clipped((rect.x0, rect.y0, rect.x1, rect.y1), &clips)
            .map(|(x0, y0, x1, y1)| accesskit::Rect { x0, y0, x1, y1 });
        Some((rect, shown))
    }

    pub(crate) fn populate_node_info(
        &self,
        env: &mut JNIEnv,
        host: &JObject,
        id_map: &mut NodeIdMap,
        node_info: &JObject,
    ) {
        for child in self.0.filtered_children(&filter) {
            env.call_method(
                node_info,
                "addChild",
                "(Landroid/view/View;I)V",
                &[host.into(), id_map.get_or_create_java_id(&child).into()],
            )
            .unwrap();
        }
        if let Some(parent) = self.0.filtered_parent(&filter) {
            if parent.is_root() {
                env.call_method(
                    node_info,
                    "setParent",
                    "(Landroid/view/View;)V",
                    &[host.into()],
                )
                .unwrap();
            } else {
                env.call_method(
                    node_info,
                    "setParent",
                    "(Landroid/view/View;I)V",
                    &[host.into(), id_map.get_or_create_java_id(&parent).into()],
                )
                .unwrap();
            }
        }

        let boxes = self.shown_box();
        if let Some((whole, shown)) = boxes {
            let rect = shown.unwrap_or(whole);
            let location = env.new_int_array(2).unwrap();
            env.call_method(host, "getLocationOnScreen", "([I)V", &[(&location).into()])
                .unwrap();
            let mut location_buf = [0; 2];
            env.get_int_array_region(&location, 0, &mut location_buf)
                .unwrap();
            let host_screen_x = location_buf[0];
            let host_screen_y = location_buf[1];
            let android_rect_class = env.find_class("android/graphics/Rect").unwrap();
            let android_rect = env
                .new_object(
                    &android_rect_class,
                    "(IIII)V",
                    &[
                        ((rect.x0 as jint) + host_screen_x).into(),
                        ((rect.y0 as jint) + host_screen_y).into(),
                        ((rect.x1 as jint) + host_screen_x).into(),
                        ((rect.y1 as jint) + host_screen_y).into(),
                    ],
                )
                .unwrap();
            env.call_method(
                node_info,
                "setBoundsInScreen",
                "(Landroid/graphics/Rect;)V",
                &[(&android_rect).into()],
            )
            .unwrap();
        }

        if self.is_checkable() {
            env.call_method(node_info, "setCheckable", "(Z)V", &[true.into()])
                .unwrap();
            env.call_method(node_info, "setChecked", "(Z)V", &[self.is_checked().into()])
                .unwrap();
        }
        env.call_method(
            node_info,
            "setEditable",
            "(Z)V",
            &[self.is_editable().into()],
        )
        .unwrap();
        env.call_method(node_info, "setEnabled", "(Z)V", &[self.is_enabled().into()])
            .unwrap();
        env.call_method(
            node_info,
            "setFocusable",
            "(Z)V",
            &[self.is_focusable().into()],
        )
        .unwrap();
        env.call_method(node_info, "setFocused", "(Z)V", &[self.is_focused().into()])
            .unwrap();
        env.call_method(
            node_info,
            "setPassword",
            "(Z)V",
            &[self.is_password().into()],
        )
        .unwrap();
        env.call_method(
            node_info,
            "setScrollable",
            "(Z)V",
            &[self.is_scrollable().into()],
        )
        .unwrap();
        env.call_method(
            node_info,
            "setSelected",
            "(Z)V",
            &[self.is_selected().into()],
        )
        .unwrap();
        // not visible when it's scrolled right out of a `plenty-clip` scroller (Plenty Core 0.34.7), so TalkBack and
        // the screens walk don't take a row under a dialog's buttons for one they can tap
        let visible = !matches!(boxes, Some((_, None)));
        env.call_method(node_info, "setVisibleToUser", "(Z)V", &[visible.into()])
            .unwrap();
        if let Some(desc) = self.content_description() {
            let desc = env.new_string(desc).unwrap();
            env.call_method(
                node_info,
                "setContentDescription",
                "(Ljava/lang/CharSequence;)V",
                &[(&desc).into()],
            )
            .unwrap();
        }

        if let Some(text) = self.text() {
            let text = env.new_string(text).unwrap();
            env.call_method(
                node_info,
                "setText",
                "(Ljava/lang/CharSequence;)V",
                &[(&text).into()],
            )
            .unwrap();
        }
        if let Some((start, end)) = self.text_selection() {
            env.call_method(
                node_info,
                "setTextSelection",
                "(II)V",
                &[(start as jint).into(), (end as jint).into()],
            )
            .unwrap();
        }

        if let Some(url) = self.url() {
            let extras = env
                .call_method(node_info, "getExtras", "()Landroid/os/Bundle;", &[])
                .unwrap()
                .l()
                .unwrap();
            let key = env.new_string("AccessibilityNodeInfo.targetUrl").unwrap();
            let value = env.new_string(url).unwrap();
            env.call_method(
                &extras,
                "putString",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&key).into(), (&value).into()],
            )
            .unwrap();
        }

        let class_name = env.new_string(self.class_name()).unwrap();
        env.call_method(
            node_info,
            "setClassName",
            "(Ljava/lang/CharSequence;)V",
            &[(&class_name).into()],
        )
        .unwrap();

        // Plenty Software (Plenty Core 0.34.7): a piece's drawn size ("plenty-text:<needed>:<given>:<align>", in the
        // screen's pixels) as its view id, for the screens walk's layout rules (Android's bounds alone didn't show
        // words running past their button). Plenty Core 0.34.8: also the words' sizes for the lone-word check
        // ("plenty-wrap:<needed>:<given>": the width on one line and the width given)
        if let Some(id) = self
            .0
            .author_id()
            .filter(|id| id.starts_with("plenty-text:") || id.starts_with("plenty-wrap:"))
        {
            let id = env.new_string(id).unwrap();
            env.call_method(
                node_info,
                "setViewIdResourceName",
                "(Ljava/lang/String;)V",
                &[(&id).into()],
            )
            .unwrap();
        }

        let can_focus = self.is_focusable() && !self.0.is_focused();
        // Without a click action, TalkBack handles a double-tap on a range
        // control by tapping its center which can be useful to quickly
        // set a slider value in the middle.
        if self.0.is_clickable(&filter) || (can_focus && !self.is_range_control()) {
            add_action(env, node_info, ACTION_CLICK);
        }
        // Plenty Core's one change: say a clickable node is clickable, so Voice Access and Switch Access offer it
        // (they read isClickable, not the click action). To send upstream to AccessKit.
        if self.0.is_clickable(&filter) {
            env.call_method(node_info, "setClickable", "(Z)V", &[true.into()])
                .unwrap();
        }
        if can_focus {
            add_action(env, node_info, ACTION_FOCUS);
        }
        if self.0.supports_text_ranges() {
            add_action(env, node_info, ACTION_SET_SELECTION);
            add_action(env, node_info, ACTION_NEXT_AT_MOVEMENT_GRANULARITY);
            add_action(env, node_info, ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY);
            env.call_method(
                node_info,
                "setMovementGranularities",
                "(I)V",
                &[(MOVEMENT_GRANULARITY_CHARACTER
                    | MOVEMENT_GRANULARITY_WORD
                    | MOVEMENT_GRANULARITY_LINE
                    | MOVEMENT_GRANULARITY_PARAGRAPH)
                    .into()],
            )
            .unwrap();
        }
        if self.0.supports_action(Action::ScrollLeft, &filter)
            || self.0.supports_action(Action::ScrollUp, &filter)
            || self.0.supports_decrement(&filter)
        {
            add_action(env, node_info, ACTION_SCROLL_BACKWARD);
        }
        if self.0.supports_action(Action::ScrollRight, &filter)
            || self.0.supports_action(Action::ScrollDown, &filter)
            || self.0.supports_increment(&filter)
        {
            add_action(env, node_info, ACTION_SCROLL_FORWARD);
        }

        if let Some(range) = self.range() {
            let range_info = range.to_java(env);
            env.call_method(
                node_info,
                "setRangeInfo",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$RangeInfo;)V",
                &[(&range_info).into()],
            )
            .unwrap();
        }
        if self.supports_set_progress() {
            let action_class = env
                .find_class("android/view/accessibility/AccessibilityNodeInfo$AccessibilityAction")
                .unwrap();
            let action = env
                .get_static_field(
                    &action_class,
                    "ACTION_SET_PROGRESS",
                    "Landroid/view/accessibility/AccessibilityNodeInfo$AccessibilityAction;",
                )
                .unwrap()
                .l()
                .unwrap();
            env.call_method(
                node_info,
                "addAction",
                "(Landroid/view/accessibility/AccessibilityNodeInfo$AccessibilityAction;)V",
                &[(&action).into()],
            )
            .unwrap();
        }

        let live = match self.0.live() {
            Live::Off => LIVE_REGION_NONE,
            Live::Polite => LIVE_REGION_POLITE,
            Live::Assertive => LIVE_REGION_ASSERTIVE,
        };
        env.call_method(node_info, "setLiveRegion", "(I)V", &[live.into()])
            .unwrap();
    }
}
