//! Liquid Glass UI component system for `libbhoo`.
//!
//! Ported from [Liquid Glass UI](https://github.com/bilalgursen/liquid-glass)
//! at commit `bd3f6213581817b8f376e4183882c1b5e5683b1c`.
//! Copyright (c) 2026 Bilal Abdullah Gürşen — MIT License.
//! See `docs/liquid-glass/README.md` and `docs/liquid-glass/LICENSE`.

pub mod accordion;
pub mod action_button;
pub mod badge;
pub mod button;
pub mod button_group;
pub mod card;
pub mod checkbox;
pub mod date_reel;
pub mod dialog;
pub mod dropdown_menu;
pub mod icons;
pub mod input;
pub mod layer;
pub mod menu;
pub mod popover;
pub mod popup;
pub mod range_slider;
pub mod search;
pub mod select;
pub mod slide_to_confirm;
pub mod sweep;
pub mod switch;
pub mod tabs;
pub mod toast;
pub mod tokens;

pub use accordion::{GlassAccordionItem, GlassAccordionOptions, GlassAccordionState};
pub use action_button::{GlassActionButtonOptions, GlassActionState};
pub use badge::GlassBadgeOptions;
pub use button::{GlassButtonOptions, GlassButtonSize};
pub use button_group::{
    GlassButtonGroupBodyState, GlassButtonGroupItem, GlassButtonGroupOptions,
    GlassButtonGroupOrientation, GlassRevealGroupOptions, GlassRevealItem,
};
pub use card::GlassCardOptions;
pub use checkbox::GlassCheckboxOptions;
pub use date_reel::{GlassDateReelMode, GlassDateReelOptions, GlassDateReelState};
pub use dialog::{GlassDialogKind, GlassDialogOptions, GlassDialogState};
pub use dropdown_menu::{GlassDropdownItem, GlassDropdownMenuOptions};
pub use icons::GlassIcon;
pub use input::{GlassInputOptions, GlassInputSize, GlassInputState};
pub use layer::{
    GlassLayerFrame, GlassLayerState, GlassRevealState, GlassSurface, GlassWobble,
    cubic_bezier_ease,
};
pub use menu::{GlassMenuEntry, GlassMenuGrowItem, GlassMenuGrowOptions, GlassMenuOptions};
pub use popover::GlassPopoverOptions;
pub use popup::{
    GlassGrowContentState, GlassPopupAlign, GlassPopupFrame, GlassPopupOpening, GlassPopupSide,
    GlassPopupState,
};
pub use range_slider::GlassRangeSliderOptions;
pub use search::{GlassSearchItem, GlassSearchLayer, GlassSearchOptions, GlassSearchState};
pub use select::{GlassSelectOption, GlassSelectOptions};
pub use slide_to_confirm::{
    GlassSlideSize, GlassSlideState, GlassSlideToConfirmOptions, GlassSlideToConfirmState,
};
pub use sweep::{SweepFrom, SweepPageState, SweepPalette, SweepPhase};
pub use switch::GlassSwitchOptions;
pub use tabs::{GlassTabOption, GlassTabsOptions, GlassTabsOrientation};
pub use toast::{GlassToastItem, GlassToastKind, GlassToasterResult, GlassToasterState};
pub use tokens::{
    GlassMaterial, GlassOptics, GlassTempo, GlassTheme, GlassTokens, PressedLensSample,
    pressed_lens,
};

#[cfg(test)]
#[path = "mod.spec.rs"]
mod tests;
