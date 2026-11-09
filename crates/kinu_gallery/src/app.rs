use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt, App, BorderStyle, Bounds, Context, Corners, TextAlign, Window,
    WindowBounds, WindowOptions, canvas, div, fill, hsla, linear_color_stop, linear_gradient,
    point, prelude::*, px, quad, rgb, size, transparent_black,
};

gpui::actions!(kinu_demo, [FocusNext, FocusPrevious]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum GalleryPage {
    Accordion,
    AlertDialog,
    Avatar,
    Autocomplete,
    Button,
    Checkbox,
    CheckboxGroup,
    Collapsible,
    Combobox,
    ContextMenu,
    Dialog,
    Drawer,
    Field,
    Fieldset,
    Form,
    Input,
    NumberField,
    OtpField,
    Popover,
    RadioGroup,
    ScrollArea,
    Select,
    PreviewCard,
    Progress,
    Meter,
    Menu,
    Menubar,
    NavigationMenu,
    Separator,
    Slider,
    Switch,
    Tabs,
    Toggle,
    ToggleGroup,
    Toast,
    Toolbar,
    Tooltip,
    StyledButton,
    StyledInput,
    StyledSeparator,
    Rendering,
}
impl GalleryPage {
    const COMPONENTS: [Self; 37] = [
        Self::Accordion,
        Self::AlertDialog,
        Self::Avatar,
        Self::Autocomplete,
        Self::Button,
        Self::Checkbox,
        Self::CheckboxGroup,
        Self::Collapsible,
        Self::Combobox,
        Self::ContextMenu,
        Self::Dialog,
        Self::Drawer,
        Self::Field,
        Self::Fieldset,
        Self::Form,
        Self::Input,
        Self::NumberField,
        Self::OtpField,
        Self::Popover,
        Self::RadioGroup,
        Self::ScrollArea,
        Self::Select,
        Self::PreviewCard,
        Self::Progress,
        Self::Meter,
        Self::Menu,
        Self::Menubar,
        Self::NavigationMenu,
        Self::Separator,
        Self::Slider,
        Self::Switch,
        Self::Tabs,
        Self::Toggle,
        Self::ToggleGroup,
        Self::Toast,
        Self::Toolbar,
        Self::Tooltip,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::Accordion => "Accordion",
            Self::AlertDialog => "AlertDialog",
            Self::Avatar => "Avatar",
            Self::Autocomplete => "Autocomplete",
            Self::Button | Self::StyledButton => "Button",
            Self::Checkbox => "Checkbox",
            Self::CheckboxGroup => "CheckboxGroup",
            Self::Collapsible => "Collapsible",
            Self::Combobox => "Combobox",
            Self::ContextMenu => "ContextMenu",
            Self::Dialog => "Dialog",
            Self::Drawer => "Drawer",
            Self::Field => "Field",
            Self::Fieldset => "Fieldset",
            Self::Form => "Form",
            Self::Input | Self::StyledInput => "Input",
            Self::NumberField => "NumberField",
            Self::OtpField => "OtpField",
            Self::Popover => "Popover",
            Self::RadioGroup => "RadioGroup",
            Self::ScrollArea => "ScrollArea",
            Self::Select => "Select",
            Self::PreviewCard => "PreviewCard",
            Self::Progress => "Progress",
            Self::Meter => "Meter",
            Self::Menu => "Menu",
            Self::Menubar => "Menubar",
            Self::NavigationMenu => "NavigationMenu",
            Self::Separator | Self::StyledSeparator => "Separator",
            Self::Slider => "Slider",
            Self::Switch => "Switch",
            Self::Tabs => "Tabs",
            Self::Toggle => "Toggle",
            Self::ToggleGroup => "ToggleGroup",
            Self::Toast => "Toast",
            Self::Toolbar => "Toolbar",
            Self::Tooltip => "Tooltip",
            Self::Rendering => "Rendering",
        }
    }
    fn search_results(query: &str, candidates: Vec<Self>) -> Vec<Self> {
        fn key(value: &str) -> String {
            value
                .chars()
                .filter(|character| character.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect()
        }
        let query = key(query);
        candidates
            .into_iter()
            .filter(|page| key(page.title()).contains(&query))
            .collect()
    }
    fn layer(self) -> GalleryLayer {
        match self {
            Self::StyledButton | Self::StyledInput | Self::StyledSeparator => {
                GalleryLayer::Components
            }
            _ => GalleryLayer::Primitives,
        }
    }
    fn description(self) -> &'static str {
        match self.docs() {
            Some(docs) => docs.summary,
            None => "Explore scrolling, scaling, backdrop blur, and alpha masks.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GalleryLayer {
    Primitives,
    Components,
}
impl GalleryLayer {
    fn label(self) -> &'static str {
        match self {
            Self::Primitives => "Primitives",
            Self::Components => "Components",
        }
    }
    fn pages(self) -> Vec<GalleryPage> {
        match self {
            Self::Primitives => GalleryPage::COMPONENTS
                .into_iter()
                .chain(std::iter::once(GalleryPage::Rendering))
                .collect(),
            Self::Components => vec![
                GalleryPage::StyledButton,
                GalleryPage::StyledInput,
                GalleryPage::StyledSeparator,
            ],
        }
    }
    fn landing(self) -> GalleryPage {
        match self {
            Self::Primitives => GalleryPage::Button,
            Self::Components => GalleryPage::StyledButton,
        }
    }
}

struct ApiEntry {
    name: &'static str,
    value_type: &'static str,
    default: &'static str,
    description: &'static str,
}
struct DocExample {
    title: &'static str,
    description: &'static str,
    code: &'static str,
}
const SIDEBAR_WIDTH: f32 = 280.;
const DOCUMENT_PADDING: f32 = 48.;

/// Ordinary document flow with explicit gaps, without flex intrinsic sizing across sections.
#[derive(IntoElement)]
struct DocumentFlow {
    element: gpui::Div,
    children: Vec<gpui::AnyElement>,
    gap: gpui::Pixels,
}
impl DocumentFlow {
    fn new(gap: gpui::Pixels) -> Self {
        Self {
            element: div().block(),
            children: Vec::new(),
            gap,
        }
    }
}
impl Styled for DocumentFlow {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.element.style()
    }
}
impl ParentElement for DocumentFlow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(elements);
    }
}
impl RenderOnce for DocumentFlow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut children = Vec::with_capacity(self.children.len() * 2);
        for (index, child) in self.children.into_iter().enumerate() {
            if index > 0 {
                children.push(div().h(self.gap).into_any_element());
            }
            children.push(child);
        }
        self.element.children(children)
    }
}

struct PreviewDefinition {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    source: &'static str,
    max_width: f32,
    create: fn(&mut Window, &mut App) -> gpui::AnyView,
}
fn preview_view<V: Render>(
    id: &'static str,
    init: fn(&mut Context<V>) -> V,
    window: &mut Window,
    cx: &mut App,
) -> gpui::AnyView {
    window.use_keyed_state(id, cx, |_, cx| init(cx)).into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DocumentPart {
    Title,
    MainPreview,
    Introduction,
    Example(usize),
    Api,
}
struct GalleryDocument {
    page: GalleryPage,
    style: usize,
    parts: Vec<DocumentPart>,
    list: gpui::ListState,
    focus: Vec<gpui::FocusHandle>,
    code: std::collections::HashMap<&'static str, gpui::Entity<bool>>,
    installation: gpui::Entity<bool>,
    manual_sources: std::collections::HashMap<(usize, usize), gpui::SharedString>,
    previews: std::collections::HashMap<&'static str, gpui::AnyView>,
}
impl GalleryDocument {
    fn new(page: GalleryPage, style: usize, cx: &mut App) -> Self {
        let mut parts = vec![DocumentPart::Title, DocumentPart::MainPreview];
        let mut code = std::collections::HashMap::new();
        code.insert("main-preview", cx.new(|_| false));
        if let Some(docs) = page.docs() {
            parts.push(DocumentPart::Introduction);
            for (index, definition) in docs.previews.iter().enumerate() {
                code.entry(definition.id)
                    .or_insert_with(|| cx.new(|_| false));
                if index > 0 {
                    parts.push(DocumentPart::Example(index));
                }
            }
            parts.push(DocumentPart::Api);
        }
        let focus: Vec<_> = parts.iter().map(|_| cx.focus_handle()).collect();
        let list = gpui::ListState::new(0, gpui::ListAlignment::Top, px(64.)).measure_all();
        list.splice_focusable(0..0, focus.iter().cloned().map(Some));
        Self {
            page,
            style,
            parts,
            list,
            focus,
            code,
            installation: cx.new(|_| false),
            manual_sources: Default::default(),
            previews: Default::default(),
        }
    }
    fn index(&self, part: DocumentPart) -> usize {
        self.parts
            .iter()
            .position(|item| *item == part)
            .expect("Document part must exist")
    }
    fn preview_index(&self, id: &str) -> usize {
        if id == "main-preview" {
            return self.index(DocumentPart::MainPreview);
        }
        let index = self
            .page
            .docs()
            .expect("Portable examples require documentation")
            .previews
            .iter()
            .position(|definition| definition.id == id)
            .expect("Preview id must exist");
        self.index(DocumentPart::Example(index))
    }
}

struct ComponentDocs {
    summary: &'static str,
    installation: Option<&'static str>,
    manual: Option<&'static str>,
    previews: &'static [PreviewDefinition],
    guidelines: &'static [&'static str],
    anatomy: &'static str,
    api: &'static [ApiEntry],
    example: Option<DocExample>,
}
impl GalleryPage {
    fn docs(self) -> Option<&'static ComponentDocs> {
        match self {
            Self::StyledButton => Some(&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --style {style} --base-color {base_color}\ncargo kinu add button",
                ),
                manual: Some("button"),
                summary: "A styled button with application-owned theme tokens.",
                guidelines: &[
                    "Run cargo kinu init, then cargo kinu add button in your Rust crate.",
                    "Call theme::install(cx)? once before opening a window to load the theme and register its fonts.",
                    "Edit the installed button and theme files to customize your application. Use button_variants with gpui::Link for navigation.",
                ],
                anatomy: include_str!("previews/components/button/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "variant",
                        value_type: "ButtonVariant",
                        default: "Default",
                        description: "Default, Destructive, Outline, Secondary, Ghost, or Link.",
                    },
                    ApiEntry {
                        name: "size",
                        value_type: "ButtonSize",
                        default: "Default",
                        description: "Default, Xs, Sm, Lg, Icon, IconXs, IconSm, or IconLg.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Suppresses activation and dims the control.",
                    },
                    ApiEntry {
                        name: "button_type",
                        value_type: "ButtonType",
                        default: "Button",
                        description: "Submit also submits the containing Form.",
                    },
                    ApiEntry {
                        name: "on_click",
                        value_type: "callback",
                        default: "None",
                        description: "Uses kinu_ui's shared pointer, keyboard, and accessibility activation.",
                    },
                    ApiEntry {
                        name: "icon_start / icon_end",
                        value_type: "impl IntoElement",
                        default: "None",
                        description: "Places an icon before or after the label and sets its default inline padding marker.",
                    },
                    ApiEntry {
                        name: "icon_spacing",
                        value_type: "IconSpacing",
                        default: "Icon position",
                        description: "Overrides the inline padding marker independently of the icon position.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Button",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/demo.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-demo",
                                |_| {
                                    crate::previews::components::button::demo::ButtonDemoExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-size-preview",
                        title: "Size",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/size.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-size",
                                |_| {
                                    crate::previews::components::button::size::ButtonSizeExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-default-preview",
                        title: "Default",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/default.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-default",
                                |_| {
                                    crate::previews::components::button::default::ButtonDefaultExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-outline-preview",
                        title: "Outline",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/outline.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-outline",
                                |_| {
                                    crate::previews::components::button::outline::ButtonOutlineExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-secondary-preview",
                        title: "Secondary",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/secondary.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-secondary",
                                |_| {
                                    crate::previews::components::button::secondary::ButtonSecondaryExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-ghost-preview",
                        title: "Ghost",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/ghost.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-ghost",
                                |_| {
                                    crate::previews::components::button::ghost::ButtonGhostExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-destructive-preview",
                        title: "Destructive",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/destructive.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-destructive",
                                |_| {
                                    crate::previews::components::button::destructive::ButtonDestructiveExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-link-preview",
                        title: "Link",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/link.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-link",
                                |_| {
                                    crate::previews::components::button::link::ButtonLinkExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-icon-preview",
                        title: "Icon",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/icon.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-icon",
                                |_| {
                                    crate::previews::components::button::icon::ButtonIconExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-with_icon-preview",
                        title: "With Icon",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/with_icon.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-with_icon",
                                |_| {
                                    crate::previews::components::button::with_icon::ButtonWithIconExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-rounded-preview",
                        title: "Rounded",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/rounded.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-rounded",
                                |_| {
                                    crate::previews::components::button::rounded::ButtonRoundedExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-spinner-preview",
                        title: "Spinner",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/spinner.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-spinner",
                                |_| {
                                    crate::previews::components::button::spinner::ButtonSpinnerExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-group-preview",
                        title: "Button Group",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/group.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-group",
                                |_| {
                                    crate::previews::components::button::group::ButtonGroupExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "styled-as_link-preview",
                        title: "As Link",
                        description: "",
                        max_width: 640.,
                        source: include_str!("previews/components/button/as_link.rs"),
                        create: |window, cx| {
                            preview_view(
                                "styled-as_link",
                                |_| {
                                    crate::previews::components::button::as_link::ButtonAsLinkExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }),
            Self::StyledInput => Some(&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --style {style} --base-color {base_color}\ncargo kinu add input",
                ),
                manual: Some("input"),
                summary: "A styled single-line input. Dimensions and colors come from the installed style.",
                guidelines: &[
                    "Run cargo kinu init, then cargo kinu add input in your Rust crate.",
                    "Call theme::install(cx)? once before opening a window to load the theme and register its fonts.",
                    "Pass the current string on each render. Editing, focus, and text input stay in kinu_ui.",
                    "invalid changes the border and ring only. Put the input in a Field when you need a label or a validation message.",
                    "This input has no file value. Edit the installed input.rs to change dimensions, colors, and the focus ring.",
                ],
                anatomy: include_str!("previews/components/input/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value)",
                        value_type: "ElementId, SharedString",
                        default: "Required",
                        description: "Creates a controlled input. The caller passes the current string on each render.",
                    },
                    ApiEntry {
                        name: "placeholder",
                        value_type: "SharedString",
                        default: "Empty",
                        description: "Shown while the value is empty, in the muted foreground color.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Stops editing and dims the control.",
                    },
                    ApiEntry {
                        name: "read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Keeps the value selectable without accepting edits.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the accessible name when the surrounding text is not the label.",
                    },
                    ApiEntry {
                        name: "invalid",
                        value_type: "bool",
                        default: "false",
                        description: "Changes the border and focus ring only. It does not set an accessibility invalid state. Field owns validation.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the edited string. Store it and pass it back to new on the next render.",
                    },
                    ApiEntry {
                        name: "on_submit",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the current string when the input is submitted.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Placeholder",
                        description: "",
                        source: crate::previews::components::input::PLACEHOLDER_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-input-placeholder",
                                |_| {
                                    crate::previews::components::input::placeholder::PlaceholderInputExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "disabled",
                        title: "Disabled",
                        description: "Disabled inputs keep their value and do not accept edits.",
                        source: crate::previews::components::input::DISABLED_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-input-disabled",
                                |_| {
                                    crate::previews::components::input::disabled::DisabledInputExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "invalid",
                        title: "Invalid",
                        description: "The invalid border and ring are visual. Field still owns the validation state.",
                        source: crate::previews::components::input::INVALID_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-input-invalid",
                                |_| {
                                    crate::previews::components::input::invalid::InvalidInputExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }),
            Self::StyledSeparator => Some(&ComponentDocs {
                installation: Some(
                    "cargo install --path <kinu>/crates/kinu_cli\ncargo kinu init --kinu-path <kinu> --style {style} --base-color {base_color}\ncargo kinu add separator",
                ),
                manual: Some("separator"),
                summary: "A styled separator for dividing content horizontally or vertically.",
                guidelines: &[
                    "Run cargo kinu init, then cargo kinu add separator in your Rust crate.",
                    "Call theme::install(cx)? once before opening a window to load the theme and register its fonts.",
                    "Set the orientation to Vertical for inline groups. Use Decorative when the line carries no section meaning.",
                    "Edit the installed separator and theme files to customize your application.",
                ],
                anatomy: include_str!("previews/components/separator/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new",
                        value_type: "id",
                        default: "Required",
                        description: "Creates a horizontal separator using the theme's border token.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Horizontal / Vertical",
                        default: "Horizontal",
                        description: "Sets the line direction. Vertical separators stretch to their container's cross axis.",
                    },
                    ApiEntry {
                        name: "kind",
                        value_type: "Semantic / Decorative",
                        default: "Semantic",
                        description: "Controls whether assistive technology receives a section boundary.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Horizontal",
                        description: "",
                        source: crate::previews::components::separator::HORIZONTAL_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-separator-main-preview",
                                |_| {
                                    crate::previews::components::separator::horizontal::HorizontalSeparatorExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "vertical",
                        title: "Vertical",
                        description: "",
                        source: crate::previews::components::separator::VERTICAL_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-separator-vertical",
                                |_| {
                                    crate::previews::components::separator::vertical::VerticalSeparatorExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "vertical-menu",
                        title: "Vertical Menu",
                        description: "",
                        source: crate::previews::components::separator::VERTICAL_MENU_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-separator-vertical-menu",
                                |_| {
                                    crate::previews::components::separator::vertical_menu::VerticalMenuSeparatorExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "in-list",
                        title: "In List",
                        description: "",
                        source: crate::previews::components::separator::IN_LIST_SOURCE,
                        max_width: 416.,
                        create: |window, cx| {
                            preview_view(
                                "styled-separator-in-list",
                                |_| {
                                    crate::previews::components::separator::in_list::InListSeparatorExample::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }),
            Self::Button => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::button::BASIC_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "button-basic",
                                |_| crate::previews::button::basic::BasicButton::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "button-loading-preview",
                        title: "Loading states",
                        description: "Keep the button focusable while its action is pending. Set accessibility_label to the changing visible label so assistive technology receives the pending action's name explicitly.",
                        source: crate::previews::button::LOADING_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "button-loading",
                                |_| crate::previews::button::loading::LoadingButton::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A control that performs an action.",
                guidelines: &[
                    "Set button_type(ButtonType::Submit) to submit the containing Form. The default ButtonType::Button only invokes its action.",
                    "Use a button for actions, and keep its accessible label descriptive. Native Kinu controls do not replace HTML tags; navigation should use a control with link semantics rather than a Button.",
                    "Click, Enter, Space, and accessibility activation invoke on_click. Disabled buttons cannot activate. By default, they also leave Tab traversal.",
                ],
                anatomy: include_str!("previews/button/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Creates a button with a stable element identity.",
                    },
                    ApiEntry {
                        name: "button_type",
                        value_type: "ButtonType",
                        default: "ButtonType::Button",
                        description: "Button invokes its action; Submit also submits the containing Form unless the action prevents the default.",
                    },
                    ApiEntry {
                        name: "on_click",
                        value_type: "callback",
                        default: "None",
                        description: "Receives the activation event, window, and app context.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Prevents activation. By default, also excludes the button from Tab traversal.",
                    },
                    ApiEntry {
                        name: "focusable_when_disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Allows focus while disabled; activation remains blocked.",
                    },
                    ApiEntry {
                        name: "hover / active",
                        value_type: "style callback",
                        default: "None",
                        description: "Supplies hover and pointer-press styles while enabled.",
                    },
                    ApiEntry {
                        name: "track_focus",
                        value_type: "&FocusHandle",
                        default: "Automatic",
                        description: "Shares focus identity with the caller.",
                    },
                    ApiEntry {
                        name: "tab_stop",
                        value_type: "bool",
                        default: "true",
                        description: "Controls participation in Tab traversal.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides the accessible name.",
                    },
                    ApiEntry {
                        name: "focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                ],
                example: None,
            }),
            Self::Checkbox => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::checkbox::BASIC_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "checkbox-basic",
                                |_| crate::previews::checkbox::basic::BasicCheckbox::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "checkbox-mixed-preview",
                        title: "Mixed state",
                        description: "Use CheckState::Mixed for a partially selected set. Activating it selects the checkbox.",
                        source: crate::previews::checkbox::MIXED_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "checkbox-mixed",
                                |_| crate::previews::checkbox::mixed::MixedCheckbox::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A checkbox with checked, unchecked, and mixed states.",
                guidelines: &[
                    "Give the checkbox an accessible name. Field and FieldLabel associate a visible label with the control and activate it when the label is clicked.",
                    "Store CheckState in the view and accept changes through on_change. Click or Space toggles it; Enter does not.",
                ],
                anatomy: include_str!("previews/checkbox/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, state)",
                        value_type: "ElementId, CheckState",
                        default: "Required",
                        description: "Creates a controlled checkbox.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&CheckState)",
                        default: "None",
                        description: "Reports the proposed value; persist it and render it back.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Prevents pointer and keyboard activation.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides the accessible name.",
                    },
                    ApiEntry {
                        name: "focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                ],
                example: None,
            }),
            Self::CheckboxGroup => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Basic",
                        description: "",
                        source: crate::previews::checkbox_group::BASIC_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "checkbox-group-basic",
                                |_| {
                                    crate::previews::checkbox_group::basic::BasicCheckboxGroup::new(
                                    )
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "checkbox-group-parent-preview",
                        title: "Parent",
                        description: "",
                        source: crate::previews::checkbox_group::PARENT_SOURCE,
                        max_width: 360.,
                        create: |window, cx| {
                            preview_view(
                                "checkbox-group-parent",
                                |_| {
                                    crate::previews::checkbox_group::parent::ParentCheckboxGroup::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "Provides a shared state to a series of checkboxes.",
                guidelines: &[
                    "Keep selected values in application state and accept changes through on_change.",
                    "Each enabled checkbox participates in normal Tab order. Space changes its value; Enter does not.",
                    "An optional parent cycles partial selection, all, none, and the previous partial selection. Disabled child values are preserved.",
                ],
                anatomy: include_str!("previews/checkbox_group/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selected)",
                        value_type: "ElementId, Vec<T>",
                        default: "Required",
                        description: "Creates an application-controlled multiple selection.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "CheckboxGroupItem<T>",
                        default: "None",
                        description: "Adds a checkbox with a unique value and stable ID.",
                    },
                    ApiEntry {
                        name: "parent",
                        value_type: "CheckboxGroupParent",
                        default: "None",
                        description: "Adds an aggregate checkbox controlling enabled children.",
                    },
                    ApiEntry {
                        name: "parent_state",
                        value_type: "CheckState",
                        default: "Derived",
                        description: "Returns Checked, Unchecked or Mixed for the rendered child values.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback",
                        default: "None",
                        description: "Proposes the complete next selection. The application decides whether to persist it.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Blocks activation and excludes every checkbox from Tab traversal.",
                    },
                    ApiEntry {
                        name: "read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Retains focus and suppresses selection changes.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the group for assistive technology.",
                    },
                    ApiEntry {
                        name: "CheckboxGroupItem.disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Preserves this value during parent selection changes.",
                    },
                ],
                example: None,
            }),
            Self::Field => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::field::BASIC_SOURCE,
                        max_width: 256.,
                        create: |window, cx| {
                            preview_view(
                                "field-basic",
                                |_| crate::previews::field::basic::BasicField::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "field-on-blur-preview",
                        title: "Validate on blur",
                        description: "Validate the field when focus leaves its control.",
                        source: crate::previews::field::ON_BLUR_SOURCE,
                        max_width: 256.,
                        create: |window, cx| {
                            preview_view(
                                "field-on-blur",
                                |_| crate::previews::field::on_blur::BlurValidatedField::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "Labeling and validation for form controls.",
                guidelines: &[
                    "Combine a label, an application-controlled input, an error message, and a description. Style each part independently.",
                    "Choose OnBlur, OnChange, or OnSubmit validation. FieldActions::validate starts submit validation; later accepted value changes revalidate it.",
                    "Keep value changes in the control's on_change callback. A rejected value does not change dirty state or computed validity.",
                ],
                anatomy: include_str!("previews/field/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, control)",
                        value_type: "FieldControl",
                        default: "Required",
                        description: "Connects a Checkbox, Switch, RadioGroup, CheckboxGroup, Slider, or custom FieldControl.",
                    },
                    ApiEntry {
                        name: "label / description / error",
                        value_type: "FieldLabel / FieldDescription / FieldError",
                        default: "None",
                        description: "Adds separately styled field parts and associates their text with the control.",
                    },
                    ApiEntry {
                        name: "validation_mode",
                        value_type: "FieldValidationMode",
                        default: "OnSubmit",
                        description: "Validates on blur, on accepted changes, or through FieldActions::validate.",
                    },
                    ApiEntry {
                        name: "required",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides a message when the control is empty. Untouched initial missing values wait for explicit validation.",
                    },
                    ApiEntry {
                        name: "validate",
                        value_type: "callback(&Value) -> Vec<SharedString>",
                        default: "None",
                        description: "Runs synchronous custom validation. An empty list is valid.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "&FieldActions",
                        default: "None",
                        description: "Keeps a stable validate/reset handle. Reset clears field state and uses the current value as its new baseline.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables the input and label interaction and suspends computed validation.",
                    },
                    ApiEntry {
                        name: "invalid / external_errors",
                        value_type: "bool / Vec<SharedString>",
                        default: "false / empty",
                        description: "Adds application-controlled invalidity and server error messages independently of computed validation.",
                    },
                    ApiEntry {
                        name: "on_state_change",
                        value_type: "callback(&FieldState)",
                        default: "None",
                        description: "Reports disabled, touched, dirty, filled, focused, and validity state.",
                    },
                    ApiEntry {
                        name: "FieldControl::field_is_dirty",
                        value_type: "(&Self::Value, &Self::Value) -> bool",
                        default: "PartialEq",
                        description: "Compares the current value with its initial baseline for dirty state. Validation and submitted values still use the original current value.",
                    },
                    ApiEntry {
                        name: "FieldErrorMatch",
                        value_type: "Invalid / ValueMissing / Custom / Always",
                        default: "Explicit",
                        description: "Selects the validation errors to display. Always permits an application-controlled message while disabled.",
                    },
                ],
                example: None,
            }),
            Self::NumberField => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::number_field::BASIC_SOURCE,
                    max_width: 224.,
                    create: |window, cx| {
                        preview_view(
                            "number-field-basic",
                            |_| crate::previews::number_field::basic::BasicNumberField::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A numeric input with increment, decrement, and scrub controls.",
                guidelines: &[
                    "Use a number field when users need to enter or adjust a numeric amount.",
                    "Arrow Up and Arrow Down change the value. Hold Shift for large steps or Alt for small steps. Home and End move to defined bounds.",
                    "Hold a stepper button to repeat, or drag the scrub label horizontally. The application accepts numeric proposals through on_change.",
                ],
                anatomy: include_str!("previews/number_field/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value)",
                        value_type: "ElementId, Option<f64>",
                        default: "Required",
                        description: "Creates an application-controlled numeric field. None represents an empty field.",
                    },
                    ApiEntry {
                        name: "on_change / on_value_committed",
                        value_type: "callback",
                        default: "None",
                        description: "Reports numeric proposals and accepted values after a completed interaction.",
                    },
                    ApiEntry {
                        name: "min / max",
                        value_type: "f64",
                        default: "±(2^53 − 1)",
                        description: "Constrains user-entered and stepped values.",
                    },
                    ApiEntry {
                        name: "step / small_step / large_step",
                        value_type: "f64",
                        default: "1 / 0.1 / 10",
                        description: "Sets regular, Alt, and Shift increments.",
                    },
                    ApiEntry {
                        name: "snap_on_step",
                        value_type: "bool",
                        default: "false",
                        description: "Aligns step-based changes to the step grid anchored at min or zero.",
                    },
                    ApiEntry {
                        name: "format",
                        value_type: "NumberFieldFormat",
                        default: "Decimal",
                        description: "Supplies a matched numeric formatter and parser, including incomplete input.",
                    },
                    ApiEntry {
                        name: "input / group / decrement / increment",
                        value_type: "parts",
                        default: "Unstyled",
                        description: "Supplies the presentation of text entry and stepper buttons.",
                    },
                    ApiEntry {
                        name: "scrub_area",
                        value_type: "NumberFieldScrubArea",
                        default: "None",
                        description: "Adds a horizontal drag surface. Each two pixels changes the value by one step.",
                    },
                    ApiEntry {
                        name: "allow_wheel_scrub",
                        value_type: "bool",
                        default: "false",
                        description: "Enables wheel stepping while the text entry has focus.",
                    },
                    ApiEntry {
                        name: "disabled / read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Blocks value changes. Read-only text remains selectable; disabled controls leave Tab traversal.",
                    },
                ],
                example: None,
            }),
            Self::Avatar => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::avatar::BASIC_SOURCE,
                    max_width: 420.0,
                    create: |window, cx| {
                        preview_view(
                            "avatar-basic",
                            |_| crate::previews::avatar::basic::BasicAvatar::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "An easily stylable avatar component.",
                guidelines: &[
                    "Compose an image and fallback content inside an Avatar. Supply an accessible name for the person or entity represented.",
                    "Configure the application HTTP client before loading remote image URLs.",
                    "The image appears only after it has loaded. The fallback appears while loading, after an error, or when no image is supplied.",
                    "Use a fallback delay to avoid briefly displaying initials for a quickly loaded image. Colors, shape, dimensions, and image fitting belong to presentation.",
                ],
                anatomy: include_str!("previews/avatar/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Creates an avatar without presentation or a Tab stop.",
                    },
                    ApiEntry {
                        name: "image",
                        value_type: "AvatarImage",
                        default: "None",
                        description: "Uses GPUI image sources and the current image cache. Replacing the source cannot display a previous request's image.",
                    },
                    ApiEntry {
                        name: "fallback",
                        value_type: "AvatarFallback",
                        default: "None",
                        description: "Supplies initials, text, or an icon while no loaded image is available.",
                    },
                    ApiEntry {
                        name: "AvatarFallback::delay",
                        value_type: "Duration",
                        default: "Zero",
                        description: "Delays fallback visibility from mounting. A fallback already shown stays available through later image changes.",
                    },
                    ApiEntry {
                        name: "AvatarImage::on_loading_status_change",
                        value_type: "callback",
                        default: "None",
                        description: "Reports loading state changes and explicit image error details.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the avatar as one image for assistive technology.",
                    },
                ],
                example: None,
            }),
            Self::Form => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Custom validation",
                    description: "",
                    source: crate::previews::form::VALIDATION_SOURCE,
                    max_width: 256.,
                    create: |window, cx| {
                        preview_view(
                            "form-validation",
                            |_| crate::previews::form::validation::ValidatedForm::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "Groups fields with coordinated validation and submission.",
                guidelines: &[
                    "Give each submitted Field a unique name. The application continues to own the control values.",
                    "A Submit button or Enter in an input validates the form. Invalid fields block submission and move focus to the first available invalid control in the current focus order.",
                    "Retain FormErrors in application state and replace it for each external response. Accepted edits clear the matching error.",
                ],
                anatomy: include_str!("previews/form/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Creates a form with its own field registry.",
                    },
                    ApiEntry {
                        name: "on_submit",
                        value_type: "callback",
                        default: "None",
                        description: "Receives typed named values after every participating field passes validation.",
                    },
                    ApiEntry {
                        name: "validation_mode",
                        value_type: "FieldValidationMode",
                        default: "OnSubmit",
                        description: "Provides a default validation mode. An individual Field can override it.",
                    },
                    ApiEntry {
                        name: "errors",
                        value_type: "&FormErrors",
                        default: "None",
                        description: "Associates external errors by Field name. Accepted value changes clear that field's form errors.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "&FormActions",
                        default: "None",
                        description: "Controls one mounted form. submit, validate, and validate_field request coordinated operations.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the form for assistive technology.",
                    },
                    ApiEntry {
                        name: "Field::name / name_with",
                        value_type: "name / conversion",
                        default: "None",
                        description: "Registers a typed submission value. Disabled fields are excluded; unnamed fields still validate.",
                    },
                    ApiEntry {
                        name: "Button::button_type",
                        value_type: "ButtonType",
                        default: "Button",
                        description: "Submit buttons request form submission. Ordinary buttons keep their existing activation behavior.",
                    },
                ],
                example: None,
            }),
            Self::Fieldset => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::fieldset::BASIC_SOURCE,
                    max_width: 256.0,
                    create: |window, cx| {
                        preview_view(
                            "fieldset-basic",
                            |_| crate::previews::fieldset::basic::BasicFieldset::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "Groups a shared legend with related controls.",
                guidelines: &[
                    "Use a fieldset to give related fields a shared accessible name. Keep an individual label on each field.",
                    "Disabling a fieldset preserves its values while preventing changes and removing descendant controls from Tab traversal.",
                    "Nested fieldsets inherit the disabled state of their ancestors. Validation remains with each Field.",
                ],
                anatomy: include_str!("previews/fieldset/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id)",
                        value_type: "ElementId",
                        default: "Required",
                        description: "Creates a group with a stable identity.",
                    },
                    ApiEntry {
                        name: "legend",
                        value_type: "FieldsetLegend",
                        default: "None",
                        description: "Names the group through its associated legend. It does not replace individual Field labels.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables descendant controls. A disabled ancestor takes precedence over a nested fieldset or control.",
                    },
                    ApiEntry {
                        name: "child / children",
                        value_type: "elements",
                        default: "None",
                        description: "Accepts Fields, nested fieldsets, layout containers, and controls.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names a group without a visible legend.",
                    },
                    ApiEntry {
                        name: "when_disabled",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles the group or legend while the fieldset is disabled.",
                    },
                ],
                example: None,
            }),
            Self::Input => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::input::BASIC_SOURCE,
                    max_width: 160.,
                    create: |window, cx| {
                        preview_view(
                            "input-basic",
                            |_| crate::previews::input::basic::BasicInput::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A single-line text input that works with Field.",
                guidelines: &[
                    "Persist proposed text through on_change. The application value is authoritative, including rejected or rewritten edits.",
                    "Use Field for the label, description, required message, and custom validation. Enter requests validation without inserting a newline.",
                    "Read-only inputs remain focusable and selectable. Disabled inputs suppress editing and leave Tab navigation.",
                ],
                anatomy: include_str!("previews/input/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value)",
                        value_type: "ElementId, SharedString",
                        default: "Required",
                        description: "Creates an application-controlled, single-line input.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&SharedString)",
                        default: "None",
                        description: "Reports proposed text. Persist it and supply it again on the next render.",
                    },
                    ApiEntry {
                        name: "placeholder",
                        value_type: "SharedString",
                        default: "Empty",
                        description: "Shows a hint while the value is empty.",
                    },
                    ApiEntry {
                        name: "read_only / disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Controls editing and focus participation independently.",
                    },
                    ApiEntry {
                        name: "on_submit",
                        value_type: "callback(&SharedString)",
                        default: "None",
                        description: "Handles Enter after composition finishes. Field validation is requested at the same boundary.",
                    },
                    ApiEntry {
                        name: "on_select",
                        value_type: "callback(&InputSelection)",
                        default: "None",
                        description: "Reports the ordered UTF-16 selection range and its direction.",
                    },
                    ApiEntry {
                        name: "track_focus",
                        value_type: "&FocusHandle",
                        default: "Automatic",
                        description: "Shares a stable focus handle with application actions.",
                    },
                    ApiEntry {
                        name: "placeholder_color / selection_color / caret_color",
                        value_type: "Hsla",
                        default: "Derived from text color",
                        description: "Styles the hint, selection highlight, and caret independently.",
                    },
                ],
                example: None,
            }),
            Self::Slider => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::slider::BASIC_SOURCE,
                        max_width: 224.0,
                        create: |window, cx| {
                            preview_view(
                                "slider-basic",
                                |_| crate::previews::slider::basic::BasicSlider::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "slider-range-preview",
                        title: "Range",
                        description: "",
                        source: crate::previews::slider::RANGE_SOURCE,
                        max_width: 224.0,
                        create: |window, cx| {
                            preview_view(
                                "slider-range",
                                |_| crate::previews::slider::range::RangeSlider::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "slider-steps-preview",
                        title: "Steps",
                        description: "",
                        source: crate::previews::slider::STEPS_SOURCE,
                        max_width: 224.0,
                        create: |window, cx| {
                            preview_view(
                                "slider-steps",
                                |_| crate::previews::slider::steps::StepsSlider::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "slider-vertical-preview",
                        title: "Vertical",
                        description: "",
                        source: crate::previews::slider::VERTICAL_SOURCE,
                        max_width: 224.0,
                        create: |window, cx| {
                            preview_view(
                                "slider-vertical",
                                |_| crate::previews::slider::vertical::VerticalSlider::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "An input for selecting a value or range within a bounded interval.",
                guidelines: &[
                    "Supply a named thumb for each value, and persist proposed values through on_change.",
                    "Use arrows for a step, Shift+arrows or Page Up/Down for a large step, and Home/End for the available bounds.",
                    "Track presses select the nearest thumb. Dragging continues outside the control; on_commit reports accepted changes when the interaction ends.",
                ],
                anatomy: include_str!("previews/slider/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value, scale, track)",
                        value_type: "SliderValue, SliderScale, SliderTrack",
                        default: "Required",
                        description: "Creates a controlled slider with caller-defined presentation.",
                    },
                    ApiEntry {
                        name: "thumb",
                        value_type: "SliderThumb",
                        default: "Required per value",
                        description: "Adds an individually focusable, named thumb.",
                    },
                    ApiEntry {
                        name: "on_change / on_commit",
                        value_type: "callback(&SliderChange)",
                        default: "None",
                        description: "Reports the value, active thumb and interaction reason. Rejected changes do not commit.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Axis",
                        default: "Horizontal",
                        description: "Chooses a horizontal or vertical control.",
                    },
                    ApiEntry {
                        name: "direction",
                        value_type: "SliderDirection",
                        default: "Ltr",
                        description: "Reverses horizontal geometry and Left/Right keys in right-to-left layouts.",
                    },
                    ApiEntry {
                        name: "collision",
                        value_type: "SliderCollision",
                        default: "Push",
                        description: "Chooses Push, Swap or None for pointer collisions between thumbs.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Suppresses input and removes thumbs from Tab navigation.",
                    },
                    ApiEntry {
                        name: "SliderScale::new",
                        value_type: "min, max, step, large_step",
                        default: "Required",
                        description: "Defines finite bounds and positive increments. The step grid starts at min.",
                    },
                    ApiEntry {
                        name: "min_steps_between_values",
                        value_type: "u32",
                        default: "0",
                        description: "Sets the minimum distance between adjacent values, in step units.",
                    },
                    ApiEntry {
                        name: "SliderThumb::value_text",
                        value_type: "SharedString",
                        default: "Numeric value",
                        description: "Provides a formatted accessible value.",
                    },
                ],
                example: None,
            }),
            Self::Switch => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::switch::BASIC_SOURCE,
                    max_width: 360.0,
                    create: |window, cx| {
                        preview_view(
                            "switch-basic",
                            |_| crate::previews::switch::basic::BasicSwitch::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A control that indicates whether a setting is on or off.",
                guidelines: &[
                    "Use a stable accessible name for the setting. Render the track and thumb as children.",
                    "Persist the checked boolean through on_change. Click, Enter, and Space request its inverse.",
                    "Read-only switches retain focus without changing value. Disabled switches also leave Tab traversal.",
                ],
                anatomy: include_str!("previews/switch/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, checked)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled switch.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&bool)",
                        default: "None",
                        description: "Reports the proposed checked value.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Prevents activation and excludes Tab focus.",
                    },
                    ApiEntry {
                        name: "read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Preserves focus while suppressing changes.",
                    },
                    ApiEntry {
                        name: "track_focus",
                        value_type: "&FocusHandle",
                        default: "Automatic",
                        description: "Shares the control focus handle.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides the accessible name.",
                    },
                    ApiEntry {
                        name: "focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                ],
                example: None,
            }),
            Self::Toggle => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::toggle::BASIC_SOURCE,
                    max_width: 360.0,
                    create: |window, cx| {
                        preview_view(
                            "toggle-basic",
                            |_| crate::previews::toggle::basic::BasicToggle::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A two-state button that can be pressed or unpressed.",
                guidelines: &[
                    "Use a stable label such as Bold; expose the pressed state independently.",
                    "Click, Enter, and Space request the inverse pressed value. Persist it through on_change.",
                ],
                anatomy: include_str!("previews/toggle/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, pressed)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled toggle button.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&bool)",
                        default: "None",
                        description: "Reports the proposed pressed value.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Prevents activation and excludes Tab focus.",
                    },
                    ApiEntry {
                        name: "track_focus",
                        value_type: "&FocusHandle",
                        default: "Automatic",
                        description: "Shares the control focus handle.",
                    },
                    ApiEntry {
                        name: "tab_stop",
                        value_type: "bool",
                        default: "true",
                        description: "Controls participation in Tab traversal.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides a stable accessible name.",
                    },
                    ApiEntry {
                        name: "focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                ],
                example: None,
            }),
            Self::RadioGroup => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::radio_group::BASIC_SOURCE,
                    max_width: 360.0,
                    create: |window, cx| {
                        preview_view(
                            "radio_group-basic",
                            |_| crate::previews::radio_group::basic::BasicRadioGroup::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A group of options with a single selected value.",
                guidelines: &[
                    "Give each RadioItem a unique ID and value. Supply the selected value and persist on_change.",
                    "Arrow keys wrap, skip disabled items, and select the next option. Space selects; Enter does not.",
                    "Tab enters at the selected enabled option, or the first enabled option when none is selected.",
                ],
                anatomy: include_str!("previews/radio_group/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selected)",
                        value_type: "ElementId, Option<T>",
                        default: "Required",
                        description: "Creates a controlled single-selection group.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "RadioItem<T>",
                        default: "Empty",
                        description: "Adds an option with a unique ID and value.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Reports the selected value.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables every option.",
                    },
                    ApiEntry {
                        name: "read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Allows focus movement without changing selection.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the group.",
                    },
                    ApiEntry {
                        name: "RadioItem.disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Excludes an option from activation and navigation.",
                    },
                    ApiEntry {
                        name: "RadioItem.focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                    ApiEntry {
                        name: "RadioItem.accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the option.",
                    },
                ],
                example: None,
            }),
            Self::Tabs => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::tabs::BASIC_SOURCE,
                        max_width: 320.0,
                        create: |window, cx| {
                            preview_view(
                                "tabs-basic",
                                |_| crate::previews::tabs::basic::BasicTabs::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "tabs-automatic-preview",
                        title: "Automatic activation",
                        description: "",
                        source: crate::previews::tabs::AUTOMATIC_SOURCE,
                        max_width: 320.0,
                        create: |window, cx| {
                            preview_view(
                                "tabs-automatic",
                                |_| crate::previews::tabs::automatic::AutomaticTabs::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "tabs-vertical-preview",
                        title: "Vertical",
                        description: "",
                        source: crate::previews::tabs::VERTICAL_SOURCE,
                        max_width: 320.0,
                        create: |window, cx| {
                            preview_view(
                                "tabs-vertical",
                                |_| crate::previews::tabs::vertical::VerticalTabs::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A component for switching between related panels.",
                guidelines: &[
                    "Give each TabItem a unique ID and value. Persist the selected value through on_change.",
                    "Manual activation moves focus with arrows, Home, or End, then selects with Enter or Space. Automatic activation also selects during arrow navigation.",
                    "Inactive panels leave input and accessibility traversal. KeepMounted preserves their local element state.",
                ],
                anatomy: include_str!("previews/tabs/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selected)",
                        value_type: "ElementId, Option<T>",
                        default: "Required",
                        description: "Creates a controlled tabs root.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "TabItem<T>",
                        default: "Empty",
                        description: "Adds a trigger and its linked panel.",
                    },
                    ApiEntry {
                        name: "list",
                        value_type: "Div",
                        default: "Unstyled",
                        description: "Provides the list layout and presentation.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Reports the proposed selected value.",
                    },
                    ApiEntry {
                        name: "activation",
                        value_type: "TabActivation",
                        default: "Manual",
                        description: "Chooses manual or automatic keyboard activation.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Orientation",
                        default: "Horizontal",
                        description: "Chooses Left/Right or Up/Down navigation.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables all tab triggers.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the tab list.",
                    },
                    ApiEntry {
                        name: "TabItem.new",
                        value_type: "id, value, Button, Div",
                        default: "Required",
                        description: "Pairs a trigger with its panel.",
                    },
                    ApiEntry {
                        name: "TabItem.disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Excludes a tab from activation and navigation.",
                    },
                    ApiEntry {
                        name: "TabItem.retention",
                        value_type: "PanelRetention",
                        default: "Unmount",
                        description: "Controls whether an inactive panel retains local element state.",
                    },
                ],
                example: None,
            }),
            Self::ToggleGroup => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::toggle_group::BASIC_SOURCE,
                        max_width: 102.0,
                        create: |window, cx| {
                            preview_view(
                                "toggle_group-basic",
                                |_| crate::previews::toggle_group::basic::BasicToggleGroup::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "toggle-group-multiple-preview",
                        title: "Multiple selection",
                        description: "",
                        source: crate::previews::toggle_group::MULTIPLE_SOURCE,
                        max_width: 102.0,
                        create: |window, cx| {
                            preview_view(
                                "toggle_group-multiple",
                                |_| {
                                    crate::previews::toggle_group::multiple::MultipleToggleGroup::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A group of toggle buttons with shared selection.",
                guidelines: &[
                    "Use Selection::Single for at most one pressed value, or Selection::Multiple for independent pressed values.",
                    "Arrow keys, Home, and End move focus without selecting. Click, Enter, or Space toggles a value. A selected value can be cleared.",
                    "Item IDs and values must be unique. Tab enters the group through one enabled item.",
                ],
                anatomy: include_str!("previews/toggle_group/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selection)",
                        value_type: "ElementId, Selection<T>",
                        default: "Required",
                        description: "Creates a controlled single- or multiple-selection group.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "ToggleGroupItem<T>",
                        default: "Empty",
                        description: "Adds a toggle with a unique ID and value.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&Selection<T>)",
                        default: "None",
                        description: "Reports the complete proposed selection.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Orientation",
                        default: "Horizontal",
                        description: "Chooses the arrow navigation axis.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables all toggles.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the group.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem.new",
                        value_type: "id, value",
                        default: "Required",
                        description: "Creates a group-owned toggle.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem.disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Excludes an item from activation and navigation.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem.accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the toggle.",
                    },
                    ApiEntry {
                        name: "ToggleGroupItem.focus_visible",
                        value_type: "style callback",
                        default: "None",
                        description: "Styles keyboard-visible focus.",
                    },
                ],
                example: None,
            }),
            Self::Toolbar => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Formatting",
                    description: "",
                    source: crate::previews::toolbar::BASIC_SOURCE,
                    max_width: 600.,
                    create: |window, cx| {
                        preview_view(
                            "toolbar-basic",
                            |_| crate::previews::toolbar::basic::BasicToolbar::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A container for grouping buttons and controls.",
                guidelines: &[
                    "Give the toolbar a descriptive accessible label and each control a clear action or state label.",
                    "Use arrow keys to move between enabled controls. Home and End reach the first and last control; Tab leaves the toolbar.",
                    "Supply Button, Toggle and Separator items. Keep toggle values in application state through on_change.",
                ],
                anatomy: include_str!("previews/toolbar/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new",
                        value_type: "ElementId",
                        default: "—",
                        description: "Creates a toolbar with stable focus identities.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "Button | Toggle | Separator",
                        default: "—",
                        description: "Adds an existing control or an unfocusable separator in render order.",
                    },
                    ApiEntry {
                        name: "orientation",
                        value_type: "Orientation",
                        default: "Horizontal",
                        description: "Chooses the arrow-key axis. Supply the matching visual layout.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables every control and removes the toolbar from Tab traversal.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "—",
                        description: "Names the toolbar for assistive technology.",
                    },
                ],
                example: None,
            }),
            Self::Collapsible => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::collapsible::BASIC_SOURCE,
                    max_width: 192.0,
                    create: |window, cx| {
                        preview_view(
                            "collapsible-basic",
                            |_| crate::previews::collapsible::basic::BasicCollapsible::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A component that reveals or hides related content.",
                guidelines: &[
                    "Persist the open value through on_open_change. Supply a Button trigger and a CollapsiblePanel.",
                    "Choose Unmount to discard local element state when closed, or KeepMounted to preserve it.",
                    "Closing a panel removes it from input traversal and restores trigger focus when focus was inside it.",
                ],
                anatomy: include_str!("previews/collapsible/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new",
                        value_type: "id, open, Button, panel",
                        default: "Required",
                        description: "Creates a controlled disclosure.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(&bool)",
                        default: "None",
                        description: "Reports the proposed open value.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables the trigger.",
                    },
                    ApiEntry {
                        name: "heading_level",
                        value_type: "usize > 0",
                        default: "None",
                        description: "Wraps the trigger in a semantic heading.",
                    },
                    ApiEntry {
                        name: "Panel.new",
                        value_type: "PanelRetention",
                        default: "Required",
                        description: "Chooses whether closed content keeps local state.",
                    },
                    ApiEntry {
                        name: "Panel.transition",
                        value_type: "PanelTransition",
                        default: "Instant",
                        description: "Chooses immediate or timed height changes.",
                    },
                    ApiEntry {
                        name: "Panel.on_state_change",
                        value_type: "callback(&PanelState)",
                        default: "None",
                        description: "Reports panel phase and measured dimensions.",
                    },
                    ApiEntry {
                        name: "Panel.accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the panel.",
                    },
                ],
                example: None,
            }),
            Self::Accordion => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::accordion::BASIC_SOURCE,
                        max_width: 320.,
                        create: |window, cx| {
                            preview_view(
                                "accordion-basic",
                                |_| crate::previews::accordion::basic::BasicAccordion::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "accordion-multiple-preview",
                        title: "Open multiple panels",
                        description: "Use AccordionSelection::Multiple to keep multiple panels open at the same time.",
                        source: crate::previews::accordion::MULTIPLE_SOURCE,
                        max_width: 320.,
                        create: |window, cx| {
                            preview_view(
                                "accordion-multiple",
                                |_| crate::previews::accordion::multiple::MultipleAccordion::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A set of collapsible panels with headings.",
                guidelines: &[],
                anatomy: include_str!("previews/accordion/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, selected)",
                        value_type: "id, AccordionSelection<T>",
                        default: "Required",
                        description: "Creates a controlled disclosure group.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "AccordionItem<T>",
                        default: "Empty",
                        description: "Adds a heading, trigger, and panel.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&AccordionSelection<T>)",
                        default: "None",
                        description: "Reports the complete proposed open selection.",
                    },
                    ApiEntry {
                        name: "disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables every trigger.",
                    },
                    ApiEntry {
                        name: "heading_level",
                        value_type: "usize > 0",
                        default: "3",
                        description: "Sets the semantic heading level.",
                    },
                    ApiEntry {
                        name: "AccordionItem.new",
                        value_type: "id, value, Button, panel",
                        default: "Required",
                        description: "Creates a section with a unique ID and value.",
                    },
                    ApiEntry {
                        name: "AccordionItem.disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables one section.",
                    },
                ],
                example: None,
            }),
            Self::Progress => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::progress::BASIC_SOURCE,
                    max_width: 240.,
                    create: |window, cx| {
                        preview_view(
                            "progress-basic",
                            |_| crate::previews::progress::basic::BasicProgress::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A display of task completion within a range.",
                guidelines: &[
                    "Use ProgressState::new(Some(value), min, max) for known completion, or None for indeterminate progress.",
                    "Provide a descriptive task label. Keep displayed text and indicator width derived from the same ProgressState.",
                    "The root is informational and does not receive Tab focus. Indicator animation belongs to the application.",
                ],
                anatomy: include_str!("previews/progress/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, state)",
                        value_type: "ElementId, ProgressState",
                        default: "Required",
                        description: "Creates an informational progress root.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the task.",
                    },
                    ApiEntry {
                        name: "value_text",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides a human-readable value.",
                    },
                    ApiEntry {
                        name: "ProgressState.new",
                        value_type: "Option<f64>, min, max",
                        default: "Required",
                        description: "Validates a finite increasing range and clamps known values.",
                    },
                    ApiEntry {
                        name: "ProgressState.value",
                        value_type: "Option<f64>",
                        default: "—",
                        description: "Returns the current value, or None when indeterminate.",
                    },
                    ApiEntry {
                        name: "ProgressState.min / max",
                        value_type: "f64",
                        default: "—",
                        description: "Return the range endpoints.",
                    },
                    ApiEntry {
                        name: "ProgressState.fraction",
                        value_type: "Option<f64>",
                        default: "—",
                        description: "Returns normalized completion from 0 to 1.",
                    },
                    ApiEntry {
                        name: "ProgressState.status",
                        value_type: "ProgressStatus",
                        default: "—",
                        description: "Returns Indeterminate, Progressing, or Complete.",
                    },
                ],
                example: None,
            }),
            Self::Meter => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::meter::BASIC_SOURCE,
                    max_width: 240.,
                    create: |window, cx| {
                        preview_view(
                            "meter-basic",
                            |_| crate::previews::meter::basic::BasicMeter::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A graphical display of a measured value within a range.",
                guidelines: &[
                    "Use a meter for measurements such as storage usage, rather than task completion.",
                    "MeterValue always has a known value. Supply a finite increasing range; values are clamped to its endpoints.",
                    "Provide a meaningful label and units through value_text. The root is informational and does not receive Tab focus.",
                ],
                anatomy: include_str!("previews/meter/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, value)",
                        value_type: "ElementId, MeterValue",
                        default: "Required",
                        description: "Creates an informational meter root.",
                    },
                    ApiEntry {
                        name: "accessibility_label",
                        value_type: "SharedString",
                        default: "None",
                        description: "Names the measurement.",
                    },
                    ApiEntry {
                        name: "value_text",
                        value_type: "SharedString",
                        default: "None",
                        description: "Provides a human-readable measurement with units.",
                    },
                    ApiEntry {
                        name: "MeterValue.new",
                        value_type: "f64, min, max",
                        default: "Required",
                        description: "Validates a finite increasing range and clamps the value.",
                    },
                    ApiEntry {
                        name: "MeterValue.value",
                        value_type: "f64",
                        default: "—",
                        description: "Returns the measurement.",
                    },
                    ApiEntry {
                        name: "MeterValue.min / max",
                        value_type: "f64",
                        default: "—",
                        description: "Return the range endpoints.",
                    },
                    ApiEntry {
                        name: "MeterValue.fraction",
                        value_type: "f64",
                        default: "—",
                        description: "Returns the normalized measurement from 0 to 1.",
                    },
                ],
                example: None,
            }),
            Self::ScrollArea => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::scroll_area::BASIC_SOURCE,
                        max_width: 384.0,
                        create: |window, cx| {
                            preview_view(
                                "scroll_area-basic",
                                |_| crate::previews::scroll_area::basic::BasicScrollArea::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "scroll-area-both-preview",
                        title: "Both scrollbars",
                        description: "",
                        source: crate::previews::scroll_area::BOTH_SOURCE,
                        max_width: 320.0,
                        create: |window, cx| {
                            preview_view(
                                "scroll_area-both",
                                |_| crate::previews::scroll_area::both::BothScrollbars::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "scroll-area-fade-preview",
                        title: "Gradient scroll fade",
                        description: "",
                        source: crate::previews::scroll_area::FADE_SOURCE,
                        max_width: 384.0,
                        create: |window, cx| {
                            preview_view(
                                "scroll_area-fade",
                                |_| crate::previews::scroll_area::fade::FadeScrollArea::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A scrollable container with customizable scrollbars.",
                guidelines: &[
                    "Give the root a size and put the content inside its viewport. Styles, thumb appearance, and scrollbar visibility belong to the application.",
                    "A viewport with overflowing content enters the Tab order. Arrow keys, Page Up, Page Down, Space, Home, and End scroll it; inputs inside keep their own keyboard behavior.",
                    "Wheel input passes to a parent at the edge. Dragging a scrollbar preserves input focus, and newly focused content is brought into view.",
                    "Direction controls the logical inline start. ScrollAreaState reports positive logical positions; an attached GPUI ScrollHandle uses negative physical offsets.",
                ],
                anatomy: include_str!("previews/scroll_area/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, viewport)",
                        value_type: "ElementId, ScrollAreaViewport",
                        default: "Required",
                        description: "Creates the root with a viewport and caller-owned content layout.",
                    },
                    ApiEntry {
                        name: "scrollbar / corner",
                        value_type: "ScrollAreaScrollbar / ScrollAreaCorner",
                        default: "None",
                        description: "Adds one track per axis and a corner that appears when both tracks overflow.",
                    },
                    ApiEntry {
                        name: "track_scroll",
                        value_type: "&ScrollHandle",
                        default: "Internal handle",
                        description: "Shares the viewport's scroll position with application controls.",
                    },
                    ApiEntry {
                        name: "direction",
                        value_type: "Direction",
                        default: "Ltr",
                        description: "Sets the logical inline start and the side of the vertical track.",
                    },
                    ApiEntry {
                        name: "overflow_edge_threshold",
                        value_type: "ScrollAreaEdges",
                        default: "Zero",
                        description: "Sets the distance from each logical edge before its overflow indicator becomes active.",
                    },
                    ApiEntry {
                        name: "on_state_change",
                        value_type: "callback(&ScrollAreaState)",
                        default: "None",
                        description: "Reports geometry, overflow, hovering, scrolling, and dragging state.",
                    },
                    ApiEntry {
                        name: "state_style",
                        value_type: "callback(&ScrollAreaState)",
                        default: "None",
                        description: "Styles the root, viewport, or content from measured scroll state.",
                    },
                    ApiEntry {
                        name: "ScrollAreaViewport::mask",
                        value_type: "callback(Bounds, &ScrollAreaState, &mut Window)",
                        default: "None",
                        description: "Paints an alpha mask over the viewport. overflow_distances returns logical edge distances in pixels.",
                    },
                    ApiEntry {
                        name: "ScrollAreaViewport::axes",
                        value_type: "ScrollAreaAxes",
                        default: "Both",
                        description: "Enables vertical, horizontal, both, or neither scroll axis.",
                    },
                    ApiEntry {
                        name: "ScrollAreaScrollbar::new",
                        value_type: "Axis, ScrollAreaThumb",
                        default: "Required",
                        description: "Creates a pointer-only track. Set its cross-axis dimension in styles.",
                    },
                    ApiEntry {
                        name: "inset / minimum_thumb_size",
                        value_type: "Pixels",
                        default: "0 / 16",
                        description: "Positions the track inside the root and sets the thumb's minimum length.",
                    },
                    ApiEntry {
                        name: "keep_mounted",
                        value_type: "bool",
                        default: "false",
                        description: "Keeps the track and a full-length thumb when content fits.",
                    },
                    ApiEntry {
                        name: "state_style / interactive_when",
                        value_type: "callback(&ScrollAreaScrollbarState)",
                        default: "None",
                        description: "Styles each track or thumb from state and controls track pointer participation separately from opacity.",
                    },
                ],
                example: None,
            }),
            Self::AlertDialog => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::alert_dialog::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "alert-dialog-basic",
                            |_| crate::previews::alert_dialog::basic::BasicAlertDialog::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A modal confirmation that requires an explicit decision.",
                guidelines: &[
                    "Store the open value in application state and accept changes in on_open_change.",
                    "Give the dialog an accessible title. Escape and Close return focus to its trigger.",
                ],
                anatomy: include_str!("previews/alert_dialog/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled alert dialog. Outside clicks do not close it.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, DialogOpenChangeReason)",
                        default: "None",
                        description: "Receives requests to open or close.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Provides the trigger and freely composed dialog content.",
                    },
                    ApiEntry {
                        name: "title / description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the accessible name and description.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "PopupActions",
                        default: "None",
                        description: "Connects application controls to controlled close requests.",
                    },
                ],
            }),
            Self::PreviewCard => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::preview_card::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "preview-card-basic",
                            |_| crate::previews::preview_card::basic::BasicPreviewCard::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A visual preview associated with a trigger.",
                guidelines: &[
                    "Keep normal trigger navigation and provide an accessible name.",
                    "Keep preview content supplementary and available at its destination.",
                ],
                anatomy: crate::previews::preview_card::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled preview card.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Provides the trigger and visual hint.",
                    },
                    ApiEntry {
                        name: "side_offset",
                        value_type: "Pixels",
                        default: "—",
                        description: "Sets the distance from the trigger.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, PreviewCardOpenChangeReason)",
                        default: "None",
                        description: "Receives requests to show or hide the hint.",
                    },
                ],
            }),
            Self::OtpField => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::otp_field::BASIC_SOURCE,
                    max_width: 320.0,
                    create: |window, cx| {
                        preview_view(
                            "otp-field-basic",
                            |_| crate::previews::otp_field::basic::BasicOtpField::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A one-time password input displayed as individual character slots.",
                guidelines: &[
                    "Give the field an accessible name and supporting description.",
                    "Store the code in application state and accept changes in on_change.",
                ],
                anatomy: crate::previews::otp_field::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, value, length)",
                        value_type: "ElementId, SharedString, usize",
                        default: "Required",
                        description: "Creates a controlled code field with a fixed number of slots.",
                    },
                    ApiEntry {
                        name: "on_change",
                        value_type: "callback(&SharedString)",
                        default: "None",
                        description: "Receives proposed code values.",
                    },
                    ApiEntry {
                        name: "slot_style / slot_focus_visible",
                        value_type: "callback(StyleRefinement)",
                        default: "None",
                        description: "Styles the character slots and focused slot.",
                    },
                ],
            }),
            Self::Toast => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::toast::BASIC_SOURCE,
                    max_width: 360.0,
                    create: |window, cx| {
                        preview_view(
                            "toast-basic",
                            |_| crate::previews::toast::basic::BasicToast::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "Generates toast notifications.",
                guidelines: &[
                    "Store the open value in application state and accept requests in on_open_change.",
                    "Provide a title and description so the notification can be announced.",
                ],
                anatomy: crate::previews::toast::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled notification.",
                    },
                    ApiEntry {
                        name: "content",
                        value_type: "Div",
                        default: "Required",
                        description: "Provides the notification content.",
                    },
                    ApiEntry {
                        name: "title / description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the accessible title and description.",
                    },
                    ApiEntry {
                        name: "timeout",
                        value_type: "ToastTimeout",
                        default: "After(5 seconds)",
                        description: "Sets the automatic dismissal delay or keeps the notification open.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "ToastActions",
                        default: "None",
                        description: "Connects application controls to dismissal requests.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, ToastOpenChangeReason)",
                        default: "None",
                        description: "Receives dismissal requests.",
                    },
                ],
            }),
            Self::Autocomplete => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::autocomplete::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "autocomplete-basic",
                            |_| crate::previews::autocomplete::basic::BasicAutocomplete::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "An input with suggestions that accepts custom text.",
                guidelines: &[
                    "Keep the input value and open state in application state.",
                    "Give the input an accessible name. Highlighting a suggestion keeps the typed text; selecting it replaces the value.",
                ],
                anatomy: crate::previews::autocomplete::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, value, open)",
                        value_type: "ElementId, SharedString, bool",
                        default: "Required",
                        description: "Creates a controlled autocomplete input.",
                    },
                    ApiEntry {
                        name: "input / content",
                        value_type: "Input / Div",
                        default: "Required",
                        description: "Supplies the editable input and suggestions appearance.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "AutocompleteItem",
                        default: "None",
                        description: "Adds named suggestions in display order.",
                    },
                    ApiEntry {
                        name: "on_value_change",
                        value_type: "callback(&SharedString, AutocompleteValueChangeReason)",
                        default: "None",
                        description: "Receives typing and accepted suggestion values.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, AutocompleteOpenChangeReason)",
                        default: "None",
                        description: "Receives opening and closing requests.",
                    },
                ],
            }),
            Self::Combobox => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::combobox::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "combobox-basic",
                            |_| crate::previews::combobox::basic::BasicCombobox::new(),
                            window,
                            cx,
                        )
                    },
                }, PreviewDefinition {
                    id: "multiple-preview",
                    title: "Multiple selection",
                    description: "Select more than one option from the filtered list.",
                    source: crate::previews::combobox::MULTIPLE_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "combobox-multiple",
                            |_| crate::previews::combobox::multiple::MultipleCombobox::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "An editable input for selecting options from a filtered list.",
                guidelines: &[
                    "Store the query, selected value and open state in application state.",
                    "Give the input an accessible name. Typing filters options without moving keyboard focus.",
                ],
                anatomy: crate::previews::combobox::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, selected, query, open)",
                        value_type: "ElementId, Option<T>, SharedString, bool",
                        default: "Required",
                        description: "Creates a controlled editable combobox.",
                    },
                    ApiEntry {
                        name: "new_selection(id, selected, query, open)",
                        value_type: "ElementId, Selection<T>, SharedString, bool",
                        default: "Required",
                        description: "Creates a controlled single or multiple selection combobox.",
                    },
                    ApiEntry {
                        name: "input / content",
                        value_type: "Input / Div",
                        default: "Required",
                        description: "Supplies the input and popup appearance.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "ComboboxItem<T>",
                        default: "None",
                        description: "Adds options in display order.",
                    },
                    ApiEntry {
                        name: "on_value_change",
                        value_type: "callback(&Option<T>, ComboboxValueChangeReason)",
                        default: "None",
                        description: "Receives selected-value changes.",
                    },
                    ApiEntry {
                        name: "on_selection_change",
                        value_type: "callback(&Selection<T>, ComboboxValueChangeReason)",
                        default: "None",
                        description: "Receives single or multiple selection changes.",
                    },
                    ApiEntry {
                        name: "on_query_change",
                        value_type: "callback(&SharedString, ComboboxQueryChangeReason)",
                        default: "None",
                        description: "Receives committed query changes.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, ComboboxOpenChangeReason)",
                        default: "None",
                        description: "Receives controlled opening and closing requests.",
                    },
                ],
            }),
            Self::ContextMenu => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::context_menu::BASIC_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "context-menu-basic",
                                |_| crate::previews::context_menu::basic::BasicContextMenu::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "submenu-preview",
                        title: "Submenu",
                        description: "Group related actions in nested menus.",
                        source: crate::previews::context_menu::SUBMENU_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "context-menu-submenu",
                                |_| {
                                    crate::previews::context_menu::submenu::SubmenuContextMenu::new(
                                    )
                                },
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A list of actions opened from a context region.",
                guidelines: &[
                    "Store the open value in application state.",
                    "Use on_invoke to handle commands. Disabled items remain discoverable and cannot be invoked.",
                ],
                anatomy: crate::previews::context_menu::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled command menu.",
                    },
                    ApiEntry {
                        name: "region / content",
                        value_type: "Div / Div",
                        default: "Required",
                        description: "Supplies the context region and popup appearance.",
                    },
                    ApiEntry {
                        name: "item / separator",
                        value_type: "MenuItem<T> / Div",
                        default: "None",
                        description: "Adds command data and separators in display order.",
                    },
                    ApiEntry {
                        name: "submenu / open_path / on_open_path_change",
                        value_type: "MenuSubmenu<T> / Vec<ElementId> / callback",
                        default: "No expanded branches",
                        description: "Adds nested command data and controls the expanded branch path.",
                    },
                    ApiEntry {
                        name: "on_invoke",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Handles an enabled command.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, ContextMenuOpenChangeReason)",
                        default: "None",
                        description: "Receives controlled opening and closing requests.",
                    },
                ],
            }),
            Self::NavigationMenu => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::navigation_menu::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "navigation-menu-basic",
                            |_| crate::previews::navigation_menu::basic::BasicNavigationMenu::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "Navigation links grouped into disclosure panels.",
                guidelines: &[
                    "Keep the open panel ID in application state.",
                    "Use ordinary Tab navigation for links. Opening a panel leaves focus on its trigger; Tab moves into its content.",
                ],
                anatomy: crate::previews::navigation_menu::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, Option<ElementId>",
                        default: "Required",
                        description: "Creates controlled navigation disclosures.",
                    },
                    ApiEntry {
                        name: "panel",
                        value_type: "NavigationPanel<T>",
                        default: "None",
                        description: "Adds a styled trigger and link panel.",
                    },
                    ApiEntry {
                        name: "link",
                        value_type: "NavigationLink<T>",
                        default: "None",
                        description: "Adds an ordinary top-level destination.",
                    },
                    ApiEntry {
                        name: "on_navigate",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Handles destination activation.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(&Option<ElementId>, NavigationOpenChangeReason)",
                        default: "None",
                        description: "Receives opening, switching and closing requests.",
                    },
                ],
            }),
            Self::Menubar => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::menubar::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "menubar-basic",
                            |_| crate::previews::menubar::basic::BasicMenubar::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A horizontal bar of command menus.",
                guidelines: &[
                    "Keep the open menu ID in application state.",
                    "Use arrow keys to move between menus. Each menu shares the command-menu input rules.",
                ],
                anatomy: crate::previews::menubar::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open_menu)",
                        value_type: "ElementId, Option<ElementId>",
                        default: "Required",
                        description: "Creates a controlled menubar.",
                    },
                    ApiEntry {
                        name: "menu",
                        value_type: "MenubarMenu<T>",
                        default: "None",
                        description: "Adds a caller-styled trigger and command surface.",
                    },
                    ApiEntry {
                        name: "MenubarMenu::submenu / open_path / on_open_path_change",
                        value_type: "MenuSubmenu<T> / Vec<ElementId> / callback",
                        default: "No expanded branches",
                        description: "Controls nested branches separately for each menu.",
                    },
                    ApiEntry {
                        name: "on_invoke",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Handles an enabled command.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(&Option<ElementId>, MenubarOpenChangeReason)",
                        default: "None",
                        description: "Receives opening, switching and closing requests.",
                    },
                ],
            }),
            Self::Menu => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::menu::BASIC_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "menu-basic",
                                |_| crate::previews::menu::basic::BasicMenu::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "submenu-preview",
                        title: "Submenu",
                        description: "Group related actions in nested menus.",
                        source: crate::previews::menu::SUBMENU_SOURCE,
                        max_width: 480.0,
                        create: |window, cx| {
                            preview_view(
                                "menu-submenu",
                                |_| crate::previews::menu::submenu::SubmenuExample::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "checkbox-preview",
                        title: "Checkbox items",
                        description: "Toggle multiple options without closing the menu.",
                        source: crate::previews::menu::CHECKBOX_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "menu-checkbox",
                                |_| crate::previews::menu::checkbox::CheckboxMenu::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "radio-preview",
                        title: "Radio items",
                        description: "Choose one option without closing the menu.",
                        source: crate::previews::menu::RADIO_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "menu-radio",
                                |_| crate::previews::menu::radio::RadioMenu::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "long-list-preview",
                        title: "Long list",
                        description: "Scroll through commands with the pointer or keyboard.",
                        source: crate::previews::menu::LONG_LIST_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "menu-long-list",
                                |_| crate::previews::menu::long_list::LongListMenu::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "A list of actions opened by a button.",
                guidelines: &[
                    "Store the open value in application state.",
                    "Use on_invoke to handle commands. Disabled items remain discoverable and cannot be invoked.",
                ],
                anatomy: crate::previews::menu::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled command menu.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Supplies the trigger and popup appearance.",
                    },
                    ApiEntry {
                        name: "choices",
                        value_type: "MenuChoices<V>",
                        default: "None",
                        description: "Adds controlled radio or checkbox rows using Selection<V>.",
                    },
                    ApiEntry {
                        name: "MenuChoices::on_value_change",
                        value_type: "callback(&Selection<V>)",
                        default: "None",
                        description: "Requests a selection that the caller can accept or reject.",
                    },
                    ApiEntry {
                        name: "MenuChoice::close_on_activate",
                        value_type: "bool",
                        default: "false",
                        description: "Requests closing the menu after proposing the value.",
                    },
                    ApiEntry {
                        name: "item / separator",
                        value_type: "MenuItem<T> / Div",
                        default: "None",
                        description: "Adds command data and separators in display order.",
                    },
                    ApiEntry {
                        name: "submenu / open_path / on_open_path_change",
                        value_type: "MenuSubmenu<T> / Vec<ElementId> / callback",
                        default: "No expanded branches",
                        description: "Adds nested command data and controls the expanded branch path.",
                    },
                    ApiEntry {
                        name: "on_invoke",
                        value_type: "callback(&T)",
                        default: "None",
                        description: "Handles an enabled command.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, MenuOpenChangeReason)",
                        default: "None",
                        description: "Receives controlled opening and closing requests.",
                    },
                ],
            }),
            Self::Drawer => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::drawer::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "drawer-basic",
                            |_| crate::previews::drawer::basic::BasicDrawer::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A modal panel attached to a window edge.",
                guidelines: &[
                    "Store the open value in application state and accept changes in on_open_change.",
                    "Give the dialog an accessible title. Escape and Close return focus to its trigger.",
                ],
                anatomy: include_str!("previews/drawer/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled drawer.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, DrawerOpenChangeReason)",
                        default: "None",
                        description: "Receives requests to open or close.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Provides the trigger and freely composed dialog content.",
                    },
                    ApiEntry {
                        name: "title / description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the accessible name and description.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "PopupActions",
                        default: "None",
                        description: "Connects application controls to controlled close requests.",
                    },
                ],
            }),
            Self::Tooltip => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::tooltip::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "tooltip-basic",
                            |_| crate::previews::tooltip::basic::BasicTooltip::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A popup that appears when an element is hovered or focused, showing a hint for sighted users.",
                guidelines: &[
                    "Keep normal trigger navigation and provide an accessible name.",
                    "Keep preview content supplementary and available at its destination.",
                ],
                anatomy: crate::previews::tooltip::ANATOMY_SOURCE,
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled tooltip.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Provides the trigger and visual hint.",
                    },
                    ApiEntry {
                        name: "side_offset",
                        value_type: "Pixels",
                        default: "—",
                        description: "Sets the distance from the trigger.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, TooltipOpenChangeReason)",
                        default: "None",
                        description: "Receives requests to show or hide the hint.",
                    },
                ],
            }),
            Self::Dialog => Some(&ComponentDocs {
                example: None,
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::dialog::BASIC_SOURCE,
                    max_width: 500.0,
                    create: |window, cx| {
                        preview_view(
                            "dialog-basic",
                            |_| crate::previews::dialog::basic::BasicDialog::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A modal window that focuses attention on a task.",
                guidelines: &[
                    "Store the open value in application state and accept changes in on_open_change.",
                    "Give the dialog an accessible title. Escape and Close return focus to its trigger.",
                ],
                anatomy: include_str!("previews/dialog/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled modal dialog.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, DialogOpenChangeReason)",
                        default: "None",
                        description: "Receives requests to open or close.",
                    },
                    ApiEntry {
                        name: "trigger / content",
                        value_type: "Button / Div",
                        default: "Required",
                        description: "Provides the trigger and freely composed dialog content.",
                    },
                    ApiEntry {
                        name: "title / description",
                        value_type: "SharedString",
                        default: "None",
                        description: "Sets the accessible name and description.",
                    },
                    ApiEntry {
                        name: "actions",
                        value_type: "PopupActions",
                        default: "None",
                        description: "Connects application controls to controlled close requests.",
                    },
                ],
            }),
            Self::Popover => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::popover::NOTIFICATIONS_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "popover-notifications",
                                |_| {
                                    crate::previews::popover::notifications::NotificationsPopover::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "popover-schedule-preview",
                        title: "Notification schedule",
                        description: "Choose a notification frequency. Reopening focuses the selected frequency. Tab moves between the options and Close dismisses the popup without changing your preference.",
                        source: crate::previews::popover::SCHEDULE_SOURCE,
                        max_width: 500.0,
                        create: |window, cx| {
                            preview_view(
                                "popover-schedule",
                                crate::previews::popover::notification_schedule::NotificationSchedulePopover::new,
                                window,
                                cx,
                            )
                        },
                    },
                ],
                summary: "An accessible popup anchored to a button.",
                guidelines: &[
                    "Persist the application-owned open value in on_open_change.",
                    "Use Title and Description to name and describe the popup. Supply an accessible label when its visible content has no accessible text node.",
                    "By default, opening focuses the first tabbable content and Escape or Close returns focus to the trigger. Use initial_focus and final_focus to choose a mounted control or preserve focus.",
                ],
                anatomy: include_str!("previews/popover/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new(id, open)",
                        value_type: "ElementId, bool",
                        default: "Required",
                        description: "Creates a controlled nonmodal popover.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "callback(bool, PopoverOpenChangeReason)",
                        default: "None",
                        description: "Requests an application-owned open value after trigger, close, or dismissal input.",
                    },
                    ApiEntry {
                        name: "trigger",
                        value_type: "PopoverTrigger",
                        default: "Required",
                        description: "Provides the anchor button.",
                    },
                    ApiEntry {
                        name: "popup",
                        value_type: "PopoverPopup",
                        default: "Required",
                        description: "Contains the popup content.",
                    },
                    ApiEntry {
                        name: "PopoverPopup.initial_focus",
                        value_type: "PopoverFocusTarget",
                        default: "Default",
                        description: "Chooses the first tabbable content by default, preserves focus with None, or focuses a mounted Handle after opening.",
                    },
                    ApiEntry {
                        name: "PopoverPopup.final_focus",
                        value_type: "PopoverFocusTarget",
                        default: "Default",
                        description: "Chooses default return focus, None, or a mounted Handle after closing. Tab and FocusOut destinations take priority; removed targets cancel the focus request.",
                    },
                    ApiEntry {
                        name: "positioner",
                        value_type: "PopoverPositioner",
                        default: "Bottom, Center",
                        description: "Sets the preferred side, alignment, offsets, and collision behavior.",
                    },
                    ApiEntry {
                        name: "PopoverPositioner.arrow_padding",
                        value_type: "Pixels",
                        default: "5",
                        description: "Keeps the arrow away from the popup corners.",
                    },
                    ApiEntry {
                        name: "PopoverTitle",
                        value_type: "id, children",
                        default: "None",
                        description: "Names the popup through its accessible content or explicit accessibility_label.",
                    },
                    ApiEntry {
                        name: "PopoverDescription",
                        value_type: "id, children",
                        default: "None",
                        description: "Describes the popup through its accessible content or explicit accessibility_label.",
                    },
                    ApiEntry {
                        name: "PopoverClose",
                        value_type: "id, children",
                        default: "None",
                        description: "Requests dismissal and restores focus to the trigger by default.",
                    },
                    ApiEntry {
                        name: "PopoverArrow",
                        value_type: "id, children",
                        default: "None",
                        description: "Positions caller-provided arrow content at the resolved popup edge.",
                    },
                    ApiEntry {
                        name: "PopoverArrowState::current",
                        value_type: "&Window",
                        default: "Prepaint or paint",
                        description: "Reads the resolved side, alignment, and arrow center offset while drawing arrow content.",
                    },
                ],
                example: None,
            }),
            Self::Select => Some(&ComponentDocs {
                installation: None,
                manual: None,
                summary: "A form control for choosing values from a predefined list.",
                guidelines: &[
                    "Provide a visible FieldLabel or an accessibility_label for the trigger.",
                    "Keep value and open state in the view. Accept a requested change by updating that state.",
                    "Use Selection::Single for one value or Selection::Multiple for an ordered set. Multiple selection keeps the popup open while options are toggled.",
                    "Arrow keys highlight options while the popup is open. Enter or Space selects or toggles the highlighted option; Escape closes it.",
                    "Typing finds matching options. Use a searchable input when a long list needs filtering.",
                ],
                anatomy: include_str!("previews/select/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new",
                        value_type: "id, Selection<T>, bool",
                        default: "Required",
                        description: "Supplies the controlled value and open state. Item IDs and values must be unique.",
                    },
                    ApiEntry {
                        name: "Select::is_item_equal_to_value",
                        value_type: "Fn(&T, &T) -> bool",
                        default: "PartialEq",
                        description: "Defines equality between items and selected values. Multiple-selection dirty state compares values in order with the same function; single-selection dirty state uses PartialEq. Selection snapshots and change requests retain their original values.",
                    },
                    ApiEntry {
                        name: "trigger / positioner / popup / list",
                        value_type: "Select parts",
                        default: "Trigger required",
                        description: "Provides the application-owned presentation and popup positioning.",
                    },
                    ApiEntry {
                        name: "SelectTrigger::disabled",
                        value_type: "bool",
                        default: "false",
                        description: "Disables the trigger's input and removes it from sequential keyboard focus. Root and Field disabled states also apply.",
                    },
                    ApiEntry {
                        name: "SelectPopup::min_anchor_width",
                        value_type: "Pixels",
                        default: "None",
                        description: "Requests a minimum width from the current trigger measurement plus a layout-pixel offset.",
                    },
                    ApiEntry {
                        name: "item",
                        value_type: "SelectItem<T>",
                        default: "None",
                        description: "Registers an option value, searchable label and content.",
                    },
                    ApiEntry {
                        name: "SelectIcon / SelectItemIndicator",
                        value_type: "ParentElement",
                        default: "▼ / ✔️",
                        description: "Renders decorative content hidden from accessibility. Custom children replace the defaults, including an empty child list. SelectItemIndicator requires an enclosing SelectItem and follows that item's selected state.",
                    },
                    ApiEntry {
                        name: "SelectItemIndicator::keep_mounted",
                        value_type: "bool",
                        default: "false",
                        description: "Keeps the decorative content rendered when the item is not selected. It does not hide the content; use SelectItem::child_with_state to style it from the selected state.",
                    },
                    ApiEntry {
                        name: "SelectItemText::child / children",
                        value_type: "IntoElement / IntoIterator",
                        default: "Registered option label",
                        description: "Supplies custom visual content, including an explicitly empty child list, for the nearest enclosing SelectItem. Its registered label remains available for accessibility and typeahead.",
                    },
                    ApiEntry {
                        name: "SelectItem::child_with_state",
                        value_type: "FnOnce(SelectItemState) -> IntoElement",
                        default: "None",
                        description: "Appends item content that reads selected, highlighted, and effective disabled state, preserving child order.",
                    },
                    ApiEntry {
                        name: "SelectGroupLabel::child / children",
                        value_type: "IntoElement / IntoIterator",
                        default: "Text passed to SelectGroupLabel::new",
                        description: "Customizes the visible caption, including empty content. The text supplied to new names the group independently of its decorative caption.",
                    },
                    ApiEntry {
                        name: "group / separator",
                        value_type: "SelectGroup<T> / SelectSeparator",
                        default: "None",
                        description: "Preserves presentation order while navigation and typeahead visit only enabled options. GroupLabel names its group without becoming an option.",
                    },
                    ApiEntry {
                        name: "scroll_up_arrow / scroll_down_arrow",
                        value_type: "SelectScrollUpArrow / SelectScrollDownArrow",
                        default: "None",
                        description: "Supplies the edge indicators for the shared scrollable list. Hovering an available arrow scrolls toward that edge.",
                    },
                    ApiEntry {
                        name: "SelectValue::format_labels",
                        value_type: "Fn(&[SharedString]) -> SharedString",
                        default: "Joined labels / placeholder",
                        description: "Formats accepted labels in selection order, including an empty selection, when no explicit children or typed renderer are supplied.",
                    },
                    ApiEntry {
                        name: "SelectValue::placeholder_content",
                        value_type: "IntoElement",
                        default: "Text passed to SelectValue::new",
                        description: "Replaces the placeholder with custom content. Explicit children, a typed renderer, label formatting, and registered labels take precedence, including an empty registered label.",
                    },
                    ApiEntry {
                        name: "SelectValue::render_value::<T, E>",
                        value_type: "FnOnce(&Selection<T>) -> E",
                        default: "None",
                        description: "Renders the closest Select trigger's typed selection, including empty selections and multiple selection order. Replaces earlier explicit content; later children replace the renderer. The selected value type must match its Select root.",
                    },
                    ApiEntry {
                        name: "SelectValue::child / children",
                        value_type: "IntoElement / IntoIterator",
                        default: "Registered labels / placeholder",
                        description: "Supplies explicit content, including empty content. Later children replace a typed renderer; consecutive child calls append. Explicit content suppresses label formatting.",
                    },
                    ApiEntry {
                        name: "on_open_change",
                        value_type: "bool, SelectOpenChangeReason",
                        default: "None",
                        description: "Requests opening or dismissal without changing the caller's controlled state.",
                    },
                    ApiEntry {
                        name: "on_value_change",
                        value_type: "Selection<T>, SelectValueChangeReason",
                        default: "None",
                        description: "Requests a selected value independently of the highlighted option.",
                    },
                    ApiEntry {
                        name: "highlight_item_on_hover",
                        value_type: "bool",
                        default: "true",
                        description: "Controls pointer-hover highlighting without changing keyboard navigation or pointer selection.",
                    },
                    ApiEntry {
                        name: "actions / exit",
                        value_type: "&PopupActions / PopupExit",
                        default: "None / Immediate",
                        description: "Attaches programmatic close and retained-exit controls. Closing remains an application-controlled request.",
                    },
                    ApiEntry {
                        name: "disabled / read_only",
                        value_type: "bool",
                        default: "false",
                        description: "Disables interaction or prevents selected-value changes.",
                    },
                ],
                example: None,
                previews: &[
                    PreviewDefinition {
                        id: "main-preview",
                        title: "Default",
                        description: "",
                        source: crate::previews::select::BASIC_SOURCE,
                        max_width: 160.,
                        create: |window, cx| {
                            preview_view(
                                "select-basic",
                                |_| crate::previews::select::basic::BasicSelect::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "select-multiple-preview",
                        title: "Multiple selection",
                        description: "",
                        source: crate::previews::select::MULTIPLE_SOURCE,
                        max_width: 224.,
                        create: |window, cx| {
                            preview_view(
                                "select-multiple",
                                |_| crate::previews::select::multiple::MultipleSelect::new(),
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "select-object-values-preview",
                        title: "Object values",
                        description: "",
                        source: crate::previews::select::OBJECT_VALUES_SOURCE,
                        max_width: 256.,
                        create: |window, cx| {
                            preview_view(
                                "select-object-values",
                                |_| {
                                    crate::previews::select::object_values::ObjectValueSelect::new()
                                },
                                window,
                                cx,
                            )
                        },
                    },
                    PreviewDefinition {
                        id: "select-grouped-preview",
                        title: "Grouped",
                        description: "",
                        source: crate::previews::select::GROUPED_SOURCE,
                        max_width: 176.,
                        create: |window, cx| {
                            preview_view(
                                "select-grouped",
                                |_| crate::previews::select::grouped::GroupedSelect::new(),
                                window,
                                cx,
                            )
                        },
                    },
                ],
            }),
            Self::Separator => Some(&ComponentDocs {
                installation: None,
                manual: None,
                previews: &[PreviewDefinition {
                    id: "main-preview",
                    title: "Default",
                    description: "",
                    source: crate::previews::separator::BASIC_SOURCE,
                    max_width: 560.0,
                    create: |window, cx| {
                        preview_view(
                            "separator-basic",
                            |_| crate::previews::separator::basic::BasicSeparator::new(),
                            window,
                            cx,
                        )
                    },
                }],
                summary: "A horizontal or vertical boundary between sections.",
                guidelines: &[
                    "Use Semantic for a meaningful section boundary, or Decorative for a purely visual line.",
                    "Supply the orientation, width, height, and color in the application. Decorative lines do not contribute an accessibility node.",
                    "Separators do not receive Tab focus and cannot be activated or resized.",
                ],
                anatomy: include_str!("previews/separator/anatomy.rs"),
                api: &[
                    ApiEntry {
                        name: "new",
                        value_type: "id, Orientation, SeparatorKind",
                        default: "Required",
                        description: "Creates a separator with explicit orientation and meaning.",
                    },
                    ApiEntry {
                        name: "Orientation",
                        value_type: "Horizontal / Vertical",
                        default: "Required",
                        description: "Describes the direction of the line.",
                    },
                    ApiEntry {
                        name: "SeparatorKind",
                        value_type: "Semantic / Decorative",
                        default: "Required",
                        description: "Chooses whether to expose the section boundary to assistive technology.",
                    },
                ],
                example: None,
            }),
            Self::Rendering => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThemeMode {
    System,
    Light,
    Dark,
}
impl ThemeMode {
    fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
    fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
    fn native_appearance(self) -> Option<gpui::WindowAppearance> {
        match self {
            Self::System => None,
            Self::Light => Some(gpui::WindowAppearance::Light),
            Self::Dark => Some(gpui::WindowAppearance::Dark),
        }
    }
    fn color_scheme(self) -> Option<kinu_ui::ColorScheme> {
        self.native_appearance().map(Into::into)
    }
}

/// Tokens for documentation chrome only; examples never read this type.
#[derive(Clone, Copy)]
struct PageTheme {
    content: gpui::Rgba,
    foreground: gpui::Rgba,
    muted: gpui::Rgba,
    subtle: gpui::Rgba,
    border: gpui::Hsla,
    code_surface: gpui::Rgba,
    selected: gpui::Rgba,
    focus: gpui::Rgba,
}
impl PageTheme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                content: rgb(0x000000),
                foreground: rgb(0xe6e6e6),
                muted: rgb(0xb3b3b3),
                subtle: rgb(0x999999),
                border: hsla(0., 0., 1., 0.12),
                code_surface: rgb(0x131313),
                selected: rgb(0x292929),
                focus: rgb(0xe6e6e6),
            }
        } else {
            Self {
                content: rgb(0xffffff),
                foreground: rgb(0x2e2e2e),
                muted: rgb(0x767676),
                subtle: rgb(0x8c8c8c),
                border: hsla(0., 0., 0., 0.08),
                code_surface: rgb(0xfcfcfc),
                selected: rgb(0xf0f0f0),
                focus: rgb(0x2e2e2e),
            }
        }
    }
    /// Header controls use the documentation site's focus outline, independently of demo styles.
    fn header_control(
        self,
        id: &'static str,
        label: impl Into<gpui::SharedString>,
    ) -> kinu_ui::Button {
        let label = label.into();
        kinu_ui::Button::new(id)
            .accessibility_label(label.clone())
            .h(px(32.))
            .px(px(12.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(transparent_black())
            .rounded(px(6.))
            .text_color(self.foreground)
            .text_size(px(15.))
            .font_weight(gpui::FontWeight::NORMAL)
            .line_height(px(22.))
            .active(move |style| style.text_color(self.subtle))
            .focus_visible(move |style| {
                style
                    .outline_width(px(2.))
                    .outline_color(self.focus)
                    .outline_offset(px(-1.))
            })
            .child(label)
    }
}

/// Colors for preview surfaces and the rendering demonstration.
#[derive(Clone, Copy)]
struct PreviewTheme {
    background: gpui::Rgba,
    foreground: gpui::Rgba,
    scene: gpui::Rgba,
    scene_header: gpui::Rgba,
    scene_foreground: gpui::Rgba,
    artwork_text: gpui::Rgba,
}
impl PreviewTheme {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: rgb(0x0a0a0a),
                foreground: rgb(0xffffff),
                scene: rgb(0x152032),
                scene_header: rgb(0x202d43),
                scene_foreground: rgb(0xf4f7ff),
                artwork_text: rgb(0xf4f7ff),
            }
        } else {
            Self {
                background: rgb(0xffffff),
                foreground: rgb(0x0a0a0a),
                scene: rgb(0xeef2f8),
                scene_header: rgb(0xe0e7f0),
                scene_foreground: rgb(0x0a0a0a),
                artwork_text: rgb(0xf4f7ff),
            }
        }
    }
}

struct Gallery {
    document: Option<GalleryDocument>,
    #[cfg(test)]
    preview_card_builds: std::cell::RefCell<std::collections::HashMap<&'static str, usize>>,
    component_search: gpui::SharedString,
    theme_mode: ThemeMode,
    component_style: usize,
    component_color: usize,
    preview_theme: PreviewTheme,
    page_theme: PageTheme,
    page: GalleryPage,
    selected: Option<usize>,
    expanded: bool,
    scale_clicks: u32,
    scale_slider_value: kinu_ui::SliderValue,

    started_at: Instant,
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark;
        self.page_theme = PageTheme::new(dark);
        self.preview_theme = PreviewTheme::new(dark);
        let page_theme = self.page_theme;
        let page = self.page;
        self.prepare_document(cx);
        let document = match page.layer() {
            GalleryLayer::Primitives => self.flow_document(window, cx),
            GalleryLayer::Components => self.virtual_document(cx),
        };
        let results = GalleryPage::search_results(&self.component_search, page.layer().pages());
        let first_result = results.first().copied();
        let search_focus = window
            .use_keyed_state("gallery-search-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let search = kinu_ui::Input::new("gallery-search-input", self.component_search.clone())
            .accessibility_label("Search components")
            .placeholder("Search components…")
            .track_focus(&search_focus)
            .w_full()
            .h(px(32.))
            .px(px(10.))
            .border_1()
            .rounded(px(6.))
            .border_color(page_theme.border)
            .bg(page_theme.code_surface)
            .text_color(page_theme.foreground)
            .text_size(px(13.))
            .line_height(px(20.))
            .placeholder_color(page_theme.subtle)
            .focus(|style| style.border_color(page_theme.focus))
            .on_change(cx.listener(|demo, value: &gpui::SharedString, _, cx| {
                demo.component_search = value.clone();
                cx.notify();
            }))
            .on_submit(cx.listener(move |demo, _, _, cx| {
                if let Some(page) = first_result {
                    demo.page = page;
                    cx.notify();
                }
            }));
        div()
            .id("gallery")
            .tab_group()
            .flex()
            .flex_col()
            .size_full()
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .on_key_down(
                cx.listener(move |demo, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape"
                        && search_focus.is_focused(window)
                        && !demo.component_search.is_empty()
                    {
                        demo.component_search = "".into();
                        window.prevent_default();
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .bg(page_theme.content)
            .text_color(page_theme.foreground)
            .font_family(".SystemUIFont")
            .text_size(px(14.))
            .child(self.header(page.layer(), cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(SIDEBAR_WIDTH))
                            .h_full()
                            .flex_none()
                            .child(
                                div()
                                    .debug_selector(|| "gallery-search".into())
                                    .pt_4()
                                    .flex_none()
                                    .px_6()
                                    .pb_2()
                                    .child(search),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .flex_col()
                                    .when(
                                        results.iter().any(|item| *item != GalleryPage::Rendering),
                                        |body| {
                                            body.child(
                                                div()
                                                    .px_6()
                                                    .pt_3()
                                                    .pb_2()
                                                    .flex_none()
                                                    .debug_selector(|| {
                                                        "gallery-components-heading".into()
                                                    })
                                                    .text_size(px(13.))
                                                    .text_color(page_theme.subtle)
                                                    .child(page.layer().label()),
                                            )
                                            .children(
                                                results
                                                    .iter()
                                                    .copied()
                                                    .filter(|item| *item != GalleryPage::Rendering)
                                                    .map(|item| {
                                                        self.navigation_item(item, page).on_click(
                                                            cx.listener(move |demo, _, _, cx| {
                                                                demo.page = item;
                                                                cx.notify();
                                                            }),
                                                        )
                                                    }),
                                            )
                                        },
                                    )
                                    .when(results.contains(&GalleryPage::Rendering), |body| {
                                        body.child(
                                            div()
                                                .px_6()
                                                .pt_6()
                                                .pb_2()
                                                .flex_none()
                                                .text_size(px(13.))
                                                .text_color(page_theme.subtle)
                                                .child("Graphics"),
                                        )
                                        .child(
                                            self.navigation_item(GalleryPage::Rendering, page)
                                                .on_click(cx.listener(|demo, _, _, cx| {
                                                    demo.page = GalleryPage::Rendering;
                                                    cx.notify();
                                                })),
                                        )
                                    })
                                    .when(results.is_empty(), |body| {
                                        body.child(
                                            div()
                                                .px_6()
                                                .py_3()
                                                .debug_selector(|| "gallery-search-empty".into())
                                                .text_size(px(13.))
                                                .text_color(page_theme.muted)
                                                .child("No components found."),
                                        )
                                    })
                                    .id("gallery-navigation")
                                    .overflow_y_scroll(),
                            ),
                    )
                    .child(div().flex_1().min_w_0().h_full().child(document)),
            )
    }
}

impl Gallery {
    fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut gpui::App) {
        self.theme_mode = mode;
        cx.set_window_appearance(mode.native_appearance());
        kinu_ui::ColorScheme::set_override(mode.color_scheme(), cx);
    }
    fn apply_component_presentation(&self, cx: &mut gpui::App) {
        crate::component_catalog::style(self.component_style).apply(cx);
        crate::component_catalog::input_style(self.component_style).apply(cx);
        crate::component_catalog::palette(self.component_color)
            .with_font_sans(crate::component_catalog::font(self.component_style))
            .apply(cx);
    }
    fn prepare_document(&mut self, cx: &mut Context<Self>) {
        if self
            .document
            .as_ref()
            .is_none_or(|document| document.page != self.page)
        {
            self.document = Some(GalleryDocument::new(self.page, self.component_style, cx));
        }
        let document = self.document.as_mut().expect("Document has been created");
        if document.style != self.component_style {
            document.style = self.component_style;
            document.list.remeasure();
        }
    }
    fn preview_element(
        &mut self,
        definition: &PreviewDefinition,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::AnyElement {
        let previews = &mut self
            .document
            .as_mut()
            .expect("Document is prepared")
            .previews;
        previews
            .entry(definition.id)
            .or_insert_with(|| (definition.create)(window, cx))
            .clone()
            .into_any_element()
    }
    fn document_title(&self, page: GalleryPage) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .debug_selector(|| "gallery-title".into())
                    .text_size(px(34.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(page.title()),
            )
            .child(
                div()
                    .text_size(px(16.))
                    .text_color(self.page_theme.muted)
                    .child(page.description()),
            )
    }
    fn main_document_preview(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let page = self.page;
        let (preview, source) = if page == GalleryPage::Rendering {
            (self.preview_rendering(cx), rendering_preview_source())
        } else {
            let definition = page
                .docs()
                .and_then(|docs| docs.previews.first())
                .expect("Documentation pages must register a compiled preview");
            (
                self.preview_element(definition, window, cx),
                definition.source.to_owned(),
            )
        };
        self.preview_card("main-preview", page, preview, source, window, cx)
            .into_any_element()
    }
    fn flow_document(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let page = self.page;
        let preview = self.main_document_preview(window, cx);
        let body = DocumentFlow::new(px(24.))
            .px(px(DOCUMENT_PADDING))
            .py(px(DOCUMENT_PADDING))
            .w((window.viewport_size().width - px(SIDEBAR_WIDTH)).max(px(0.)))
            .child(self.document_title(page))
            .child(preview)
            .when(page != GalleryPage::Rendering, |body| {
                body.child(self.documentation(page, window, cx))
            });
        div()
            .size_full()
            .child(body)
            .id(("documentation", page as usize))
            .overflow_y_scroll()
            .into_any_element()
    }
    fn virtual_document(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let document = self.document.as_ref().expect("Document is prepared");
        let gallery = cx.entity().downgrade();
        gpui::list(document.list.clone(), move |index, window, cx| {
            gallery
                .update(cx, |gallery, cx| {
                    gallery.document_section(index, window, cx)
                })
                .expect("Gallery owns its document")
        })
        .with_sizing_behavior(gpui::ListSizingBehavior::Auto)
        .size_full()
        .into_any_element()
    }
    fn document_section(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let document = self.document.as_ref().expect("Document is prepared");
        let part = document.parts[index];
        let focus = document.focus[index].clone();
        let last = index + 1 == document.parts.len();
        let page = self.page;
        let content = match part {
            DocumentPart::Title => self.document_title(page).into_any_element(),
            DocumentPart::MainPreview => self.main_document_preview(window, cx),
            DocumentPart::Introduction => self
                .documentation_intro(page, window, cx)
                .into_any_element(),
            DocumentPart::Example(index) => self.documentation_example(page, index, window, cx),
            DocumentPart::Api => self.documentation_api(page).into_any_element(),
        };
        div()
            .w_full()
            .id(("document-section", index))
            .track_focus(&focus)
            .px(px(DOCUMENT_PADDING))
            .when(index == 0, |section| section.pt(px(DOCUMENT_PADDING)))
            .when(last, |section| section.pb(px(DOCUMENT_PADDING)))
            .when(!last, |section| {
                section.pb(px(
                    if matches!(part, DocumentPart::Title | DocumentPart::MainPreview) {
                        24.
                    } else {
                        16.
                    },
                ))
            })
            .child(content)
            .into_any_element()
    }

    fn header(&self, layer: GalleryLayer, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.page_theme;
        div()
            .debug_selector(|| "gallery-header".into())
            .h(px(64.))
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap_6()
            .px_6()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .debug_selector(|| "gallery-brand".into())
                    .id("kinu-logo")
                    .role(gpui::Role::Image)
                    .aria_label("Kinu")
                    .w(px(72.))
                    .h(px(72. * 91. / 283.))
                    .flex_none()
                    .child(
                        gpui::svg()
                            .data(include_bytes!("../assets/kinu.svg").as_slice())
                            .size_full()
                            .text_color(theme.foreground),
                    ),
            )
            .children(
                [GalleryLayer::Primitives, GalleryLayer::Components]
                    .into_iter()
                    .map(|destination| {
                        theme
                            .header_control(
                                match destination {
                                    GalleryLayer::Primitives => "nav-primitives",
                                    GalleryLayer::Components => "nav-components",
                                },
                                destination.label(),
                            )
                            .text_color(if layer == destination {
                                theme.foreground
                            } else {
                                theme.muted
                            })
                            .on_click(cx.listener(move |gallery, _, _, cx| {
                                gallery.page = destination.landing();
                                gallery.component_search = "".into();
                                cx.notify();
                            }))
                    }),
            )
            .child(div().flex_1())
            .when(layer == GalleryLayer::Components, |header| {
                header
                    .child(
                        theme
                            .header_control(
                                "component-style",
                                crate::component_catalog::STYLE_NAMES[self.component_style],
                            )
                            .accessibility_label(format!(
                                "Component style: {}",
                                crate::component_catalog::STYLE_NAMES[self.component_style]
                            ))
                            .on_click(cx.listener(|gallery, _, _, cx| {
                                gallery.component_style = (gallery.component_style + 1)
                                    % crate::component_catalog::STYLE_NAMES.len();
                                gallery.apply_component_presentation(cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        theme
                            .header_control(
                                "component-color",
                                crate::component_catalog::COLOR_NAMES[self.component_color],
                            )
                            .accessibility_label(format!(
                                "Base color: {}",
                                crate::component_catalog::COLOR_NAMES[self.component_color]
                            ))
                            .on_click(cx.listener(|gallery, _, _, cx| {
                                gallery.component_color = (gallery.component_color + 1)
                                    % crate::component_catalog::COLOR_NAMES.len();
                                gallery.apply_component_presentation(cx);
                                cx.notify();
                            })),
                    )
            })
            .child(
                theme
                    .header_control("theme-mode", self.theme_mode.label())
                    .accessibility_label(format!("Theme: {}", self.theme_mode.label()))
                    .on_click(cx.listener(|gallery, _, _, cx| {
                        gallery.set_theme_mode(gallery.theme_mode.next(), cx);
                        cx.notify();
                    })),
            )
    }
    fn new() -> Self {
        Self {
            document: None,
            #[cfg(test)]
            preview_card_builds: Default::default(),
            component_search: "".into(),
            theme_mode: ThemeMode::System,
            component_style: 0,
            component_color: 0,
            preview_theme: PreviewTheme::new(false),
            page_theme: PageTheme::new(false),
            page: GalleryPage::Accordion,
            selected: None,
            expanded: false,
            scale_clicks: 0,
            scale_slider_value: kinu_ui::SliderValue::Single(25.),

            started_at: Instant::now(),
        }
    }

    fn preview_rendering(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let palette = self.preview_theme;
        let started_at = self.started_at;
        let expanded = self.expanded;
        let animated_scale = move |progress| {
            if expanded {
                0.75 + 0.5 * progress
            } else {
                1.25 - 0.5 * progress
            }
        };
        div()
            .id("rendering-demo")
            .tab_group()
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.scene)
            .text_color(palette.scene_foreground)
            .child(
                div()
                    .flex_none()
                    .px_4()
                    .py_3()
                    .bg(palette.scene_header)
                    .child(match self.selected {
                        Some(row) => format!("Selected card {row:02}"),
                        None => "Scroll and click a card".into(),
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_5()
                    .px_4()
                    .h(px(72.0))
                    .flex_none()
                    .child(
                        div()
                            .id("toggle-scale")
                            .cursor_pointer()
                            .child("Scale 75% ↔ 125%")
                            .on_click(cx.listener(|demo, _, _, cx| {
                                demo.expanded = !demo.expanded;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .w(px(92.0))
                            .h(px(36.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_md()
                            .bg(rgb(0x7551bd))
                            .text_color(palette.artwork_text)
                            .cursor_pointer()
                            .child(format!("Clicks {}", self.scale_clicks))
                            .id("scaled-click-target")
                            .on_click(cx.listener(|demo, _, _, cx| {
                                demo.scale_clicks += 1;
                                cx.notify();
                            }))
                            .with_animation(
                                ("scale-preview", usize::from(self.expanded)),
                                Animation::new(Duration::from_millis(240)),
                                move |card, progress| card.scale(animated_scale(progress)),
                            ),
                    )
                    .child(div().child("Fixed neighbor"))
                    .child(
                        div()
                            .w(px(160.))
                            .h(px(28.))
                            .child(
                                kinu_ui::Slider::new(
                                    "scaled-volume",
                                    self.scale_slider_value.clone(),
                                    kinu_ui::SliderScale::new(0., 100., 1., 10.),
                                    kinu_ui::SliderTrack::new(div().bg(rgb(0x7551bd)))
                                        .w_full()
                                        .h(px(4.))
                                        .bg(palette.scene_header),
                                )
                                .w_full()
                                .h_full()
                                .thumb(
                                    kinu_ui::SliderThumb::new(
                                        "scaled-volume-thumb",
                                        "Scaled volume",
                                    )
                                    .size(px(16.))
                                    .border_1()
                                    .border_color(palette.scene_foreground)
                                    .bg(palette.background),
                                )
                                .on_change(cx.listener(
                                    |demo, change: &kinu_ui::SliderChange, _, cx| {
                                        demo.scale_slider_value = change.value.clone();
                                        cx.notify();
                                    },
                                )),
                            )
                            .with_animation(
                                ("scale-slider-preview", usize::from(self.expanded)),
                                Animation::new(Duration::from_millis(240)),
                                move |slider, progress| slider.scale(animated_scale(progress)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_4()
                    .children((1..=24).map(|row| {
                        let selected = self.selected == Some(row);
                        let colors = [0x2a4d75, 0x46634a, 0x764d3e];
                        div()
                            .id(row)
                            .mb_3()
                            .rounded_md()
                            .px_4()
                            .py_3()
                            .bg(rgb(if selected {
                                0x795eaa
                            } else {
                                colors[row % colors.len()]
                            }))
                            .cursor_pointer()
                            .on_click(cx.listener(move |demo, _, _, cx| {
                                demo.selected = Some(row);
                                cx.notify();
                            }))
                            .text_color(palette.artwork_text)
                            .child(format!("Card {row:02}"))
                    }))
                    .id("cards")
                    .overflow_y_scroll(),
            )
            .child(
                div()
                    .absolute()
                    .right(px(24.0))
                    .top(px(96.0))
                    .w(px(210.0))
                    .h(px(206.0))
                    .child(
                        canvas(
                            |_, _, _| (),
                            |bounds, (), window, _| {
                                window.paint_backdrop_blur(bounds, Corners::default(), px(12.0));
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(hsla(0.0, 0.0, 1.0, 0.18))
                            .p_4()
                            .child("Backdrop blur")
                            .child(div().mt_3().child("Alpha mask"))
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    |bounds, (), window, _| {
                                        let gradient = linear_gradient(
                                            90.0,
                                            linear_color_stop(rgb(0x5dc3fa), 0.0),
                                            linear_color_stop(rgb(0xf671ad), 1.0),
                                        );
                                        window
                                            .paint_alpha_mask(
                                                |window| window.paint_quad(fill(bounds, gradient)),
                                                |window| {
                                                    for x in [0.0, 42.0] {
                                                        let circle = Bounds::new(
                                                            bounds.origin + point(px(x), px(0.0)),
                                                            size(px(54.0), px(54.0)),
                                                        );
                                                        window.paint_quad(quad(
                                                            circle,
                                                            px(27.0),
                                                            rgb(0xffffff),
                                                            px(0.0),
                                                            transparent_black(),
                                                            BorderStyle::default(),
                                                        ));
                                                    }
                                                },
                                            )
                                            .expect(
                                                "the rendering example requires alpha-mask support",
                                            );
                                    },
                                )
                                .mt_2()
                                .w(px(96.0))
                                .h(px(54.0)),
                            )
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |bounds, (), window, cx| {
                                        let label = "Text shimmer";
                                        let run = window.text_style().to_run(label.len());
                                        let line = window.text_system().shape_line(
                                            label.into(),
                                            px(20.0),
                                            &[run],
                                            None,
                                        );
                                        let base = rgb(0xa2b2ce);
                                        let highlight = rgb(0xffffff);
                                        let band = px(22.0);
                                        let animate = !cx.reduce_motion();
                                        let phase = started_at.elapsed().as_secs_f32() / 2.0;
                                        let start_x = bounds.origin.x - band * 2.0
                                            + (line.width() + band * 2.0) * phase.fract();
                                        window
                                            .paint_alpha_mask(
                                                |window| {
                                                    window.paint_quad(fill(bounds, base));
                                                    if animate {
                                                        for (offset, from, to) in [
                                                            (px(0.0), base, highlight),
                                                            (band, highlight, base),
                                                        ] {
                                                            let strip = Bounds::new(
                                                                point(
                                                                    start_x + offset,
                                                                    bounds.origin.y,
                                                                ),
                                                                size(band, bounds.size.height),
                                                            );
                                                            window.paint_quad(fill(
                                                                strip,
                                                                linear_gradient(
                                                                    90.0,
                                                                    linear_color_stop(from, 0.0),
                                                                    linear_color_stop(to, 1.0),
                                                                ),
                                                            ));
                                                        }
                                                    }
                                                },
                                                |window| {
                                                    line.paint(
                                                        bounds.origin,
                                                        bounds.size.height,
                                                        TextAlign::Left,
                                                        None,
                                                        window,
                                                        cx,
                                                    )
                                                    .expect("the text mask must paint");
                                                },
                                            )
                                            .expect(
                                                "the rendering example requires alpha-mask support",
                                            );
                                        if animate {
                                            window.request_animation_frame();
                                        }
                                    },
                                )
                                .mt_3()
                                .w_full()
                                .h(px(28.0)),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn rendering_preview_source() -> String {
    let source = include_str!("app.rs");
    let marker = "    fn preview_rendering(";
    let start = source
        .find(marker)
        .expect("every gallery page has a preview method");
    let body = &source[start..];
    let end = body
        .find("\n    fn ")
        .or_else(|| body.find("\n}\n"))
        .expect("preview methods belong to the example implementation");
    body[..end]
        .lines()
        .map(|line| line.strip_prefix("    ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Gallery {
    fn section_heading(&self, id: &'static str, title: &'static str) -> gpui::Stateful<gpui::Div> {
        div()
            .mt_4()
            .text_size(px(21.))
            .font_weight(gpui::FontWeight::MEDIUM)
            .id(id)
            .role(gpui::Role::Heading)
            .aria_level(2)
            .aria_label(title)
            .debug_selector(move || format!("docs-{id}"))
            .child(title)
    }
    fn preview_card(
        &self,
        id: &'static str,
        page: GalleryPage,
        preview: gpui::AnyElement,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        #[cfg(test)]
        {
            *self.preview_card_builds.borrow_mut().entry(id).or_default() += 1;
        }
        let definition = page
            .docs()
            .and_then(|docs| docs.previews.iter().find(|preview| preview.id == id));
        let max_width = if page == GalleryPage::Rendering {
            560.
        } else {
            definition
                .expect("Documentation preview definition")
                .max_width
        };
        let page_theme = self.page_theme;
        let example_theme = self.preview_theme;
        let (preview_background, preview_foreground) = match page.layer() {
            GalleryLayer::Primitives => (example_theme.background, example_theme.foreground),
            GalleryLayer::Components => {
                let palette = crate::theme::ThemePalette::current(cx);
                let theme =
                    if kinu_ui::ColorScheme::current(window, cx) == kinu_ui::ColorScheme::Dark {
                        &palette.dark
                    } else {
                        &palette.light
                    };
                (theme.background.into(), theme.foreground.into())
            }
        };
        let document = self
            .document
            .as_ref()
            .expect("Document is prepared before rendering");
        let code_state = document
            .code
            .get(id)
            .expect("Preview code state must exist")
            .clone();
        let source_list = document.list.clone();
        let source_index = document.preview_index(id);
        let expanded = *code_state.read(cx);
        let copy_source = source.clone();
        div()
            .border_1()
            .border_color(page_theme.border)
            .rounded(px(12.))
            .overflow_hidden()
            .child(
                div()
                    .h(px(40.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(page_theme.border)
                    .text_size(px(13.))
                    .child("Preview"),
            )
            .child(
                div()
                    .debug_selector(|| format!("{id}-scope"))
                    .bg(preview_background)
                    .text_color(preview_foreground)
                    .font_family(".SystemUIFont")
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::NORMAL)
                    .line_height(px(20.))
                    .when(page == GalleryPage::Rendering, |card| card.h(px(540.)))
                    .when(page != GalleryPage::Rendering, |card| {
                        card.min_h(px(128.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .px_6()
                            .py_8()
                    })
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .max_w(px(max_width))
                            .when(page == GalleryPage::Rendering, |inner| {
                                inner.max_w_full().h_full()
                            })
                            .child(preview),
                    ),
            )
            .child(
                div()
                    .h(px(36.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .debug_selector(move || format!("{id}-source-header"))
                    .border_t_1()
                    .border_b_1()
                    .border_color(page_theme.border)
                    .bg(page_theme.code_surface)
                    .font_family("Courier")
                    .text_size(px(13.))
                    .child("Rust")
                    .child(
                        self.page_button(format!("{id}-copy-source"), "Copy")
                            .accessibility_label("Copy code")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copy_source.clone(),
                                ));
                            }),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .bg(page_theme.code_surface)
                    .text_color(page_theme.foreground)
                    .p_4()
                    .font_family("Courier")
                    .text_size(px(13.))
                    .child(
                        div()
                            .w_full()
                            .whitespace_normal()
                            .debug_selector(|| format!("{id}-source-line"))
                            .child(
                                source
                                    .lines()
                                    .take(if expanded { usize::MAX } else { 8 })
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ),
                    )
                    .flex()
                    .flex_col()
                    .id((id, page as usize))
                    .debug_selector(|| format!("{id}-source-viewport"))
                    .overflow_x_hidden(),
            )
            .child(
                div()
                    .h(px(36.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_end()
                    .debug_selector(move || format!("{id}-source-toggle"))
                    .bg(page_theme.code_surface)
                    .border_t_1()
                    .border_color(page_theme.border)
                    .child(
                        self.page_button(
                            format!("{id}-source-toggle"),
                            if expanded { "Hide code" } else { "Show code" },
                        )
                        .on_click(move |_, _, cx| {
                            source_list.remeasure_items(source_index..source_index + 1);
                            code_state.update(cx, |expanded, cx| {
                                *expanded = !*expanded;
                                cx.notify();
                            });
                        }),
                    ),
            )
    }

    fn documentation_code(&self, id: &'static str, source: &str) -> gpui::Stateful<gpui::Div> {
        let theme = self.page_theme;
        div()
            .w_full()
            .flex()
            .flex_col()
            .p_4()
            .bg(theme.code_surface)
            .border_1()
            .border_color(theme.border)
            .rounded(px(8.))
            .font_family("Courier")
            .text_size(px(13.))
            .text_color(theme.foreground)
            .child(
                div()
                    .w_full()
                    .whitespace_normal()
                    .debug_selector(move || format!("{id}-text"))
                    .child(source.to_owned()),
            )
            .debug_selector(move || id.into())
            .id(id)
            .overflow_x_hidden()
    }
    fn documentation(
        &mut self,
        page: GalleryPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let docs = page.docs().expect("Page has documentation");
        let intro = self
            .documentation_intro(page, window, cx)
            .into_any_element();
        let examples = (1..docs.previews.len())
            .map(|index| self.documentation_example(page, index, window, cx))
            .collect::<Vec<_>>();
        DocumentFlow::new(px(16.))
            .child(intro)
            .children(examples)
            .child(self.documentation_api(page))
    }

    fn documentation_intro(
        &mut self,
        page: GalleryPage,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.page_theme;
        let docs = page.docs().expect("component pages have documentation");
        let document = self.document.as_ref().expect("Document is prepared");
        let method = document.installation.clone();
        let installation_list = document.list.clone();
        let installation_index = document.index(DocumentPart::Introduction);
        let manual = *method.read(cx);
        DocumentFlow::new(px(16.))
            .text_size(px(14.))
            .text_color(theme.foreground)
            .when_some(docs.installation, |body, command| {
                let source = if manual {
                    let style = self.component_style;
                    let color = self.component_color;
                    let sources = &mut self
                        .document
                        .as_mut()
                        .expect("Document is prepared")
                        .manual_sources;
                    sources
                        .entry((style, color))
                        .or_insert_with(|| {
                            let environment = kinu_cli::SourceEnvironment::new(
                                crate::component_catalog::STYLE_NAMES[style],
                                crate::component_catalog::COLOR_NAMES[color],
                                "theme",
                                "ui",
                            )
                            .expect("Bundled preset must exist");
                            let mut files = kinu_cli::component_sources(
                                docs.manual.expect("Manual item must exist"),
                                &environment,
                            )
                            .expect("Bundled registry source must render");
                            assert_eq!(files.len(), 1);
                            files.remove(0).into()
                        })
                        .to_string()
                } else {
                    let command = command
                        .replace(
                            "{style}",
                            crate::component_catalog::STYLE_NAMES[self.component_style],
                        )
                        .replace(
                            "{base_color}",
                            crate::component_catalog::COLOR_NAMES[self.component_color],
                        );
                    assert!(
                        !command.contains(['{', '}']),
                        "Unresolved installation command placeholder"
                    );
                    command
                };
                let copy_source = source.clone();
                body.child(self.section_heading("installation", "Installation"))
                    .when(docs.manual.is_some(), |body| {
                        body.child(
                            div()
                                .flex()
                                .gap_2()
                                .child(self.page_button("install-cli", "CLI").on_click({
                                    let method = method.clone();
                                    let list = installation_list.clone();
                                    move |_, _, cx| {
                                        list.remeasure_items(
                                            installation_index..installation_index + 1,
                                        );
                                        method.update(cx, |value, cx| {
                                            *value = false;
                                            cx.notify();
                                        })
                                    }
                                }))
                                .child(self.page_button("install-manual", "Manual").on_click({
                                    let method = method.clone();
                                    let list = installation_list.clone();
                                    move |_, _, cx| {
                                        list.remeasure_items(
                                            installation_index..installation_index + 1,
                                        );
                                        method.update(cx, |value, cx| {
                                            *value = true;
                                            cx.notify();
                                        })
                                    }
                                }))
                                .child(div().flex_1())
                                .child(self.page_button("install-copy", "Copy").on_click(
                                    move |_, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            copy_source.clone(),
                                        ))
                                    },
                                )),
                        )
                    })
                    .child(
                        self.documentation_code("installation-code", &source)
                            .max_h(px(360.))
                            .overflow_y_scroll(),
                    )
            })
            .when(!docs.guidelines.is_empty(), |body| {
                body.child(self.section_heading("guidelines", "Usage guidelines"))
                    .children(docs.guidelines.iter().map(|text| div().child(*text)))
            })
            .child(self.section_heading("anatomy", "Anatomy"))
            .child("Import the component and compose its parts:")
            .child(self.documentation_code("anatomy-code", docs.anatomy))
            .when(docs.example.is_some() || docs.previews.len() > 1, |body| {
                body.child(self.section_heading("examples", "Examples"))
            })
            .when_some(docs.example.as_ref(), |body, example| {
                body.child(
                    div()
                        .text_size(px(18.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(example.title),
                )
                .child(example.description)
                .child(self.documentation_code("example-code", example.code))
            })
    }

    fn documentation_example(
        &mut self,
        page: GalleryPage,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let definition = &page.docs().expect("Page has examples").previews[index];
        let preview = self.preview_element(definition, window, cx);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(definition.title),
            )
            .child(definition.description)
            .child(self.preview_card(
                definition.id,
                page,
                preview,
                definition.source.to_owned(),
                window,
                cx,
            ))
            .into_any_element()
    }

    fn documentation_api(&self, page: GalleryPage) -> impl IntoElement {
        let theme = self.page_theme;
        let docs = page.docs().expect("Page has API documentation");
        DocumentFlow::new(px(16.))
            .text_size(px(14.))
            .text_color(theme.foreground)
            .child(self.section_heading("api", "API reference"))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(div().flex_1().min_w_0().child("Method / argument"))
                    .child(div().flex_1().min_w_0().child("Type"))
                    .child(div().w(px(84.)).flex_none().child("Default")),
            )
            .children(docs.api.iter().map(|entry| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .text_size(px(13.))
                            .font_family("Courier")
                            .child(div().flex_1().min_w_0().child(entry.name))
                            .child(div().flex_1().min_w_0().child(entry.value_type))
                            .child(div().w(px(84.)).flex_none().child(entry.default)),
                    )
                    .child(div().text_color(theme.muted).child(entry.description))
            }))
    }

    fn page_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<gpui::SharedString>,
    ) -> kinu_ui::Button {
        let theme = self.page_theme;
        let label = label.into();
        kinu_ui::Button::new(id)
            .accessibility_label(label.clone())
            .child(label)
            .h(px(28.))
            .px_2()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(theme.border)
            .rounded(px(6.))
            .text_color(theme.foreground)
            .text_size(px(13.))
            .focus_visible(|style| style.border_color(theme.focus))
    }
    fn navigation_item(&self, page: GalleryPage, active: GalleryPage) -> kinu_ui::Button {
        let theme = self.page_theme;
        kinu_ui::Button::new(("navigation", page as usize))
            .accessibility_label(page.title())
            .mx_4()
            .px_2()
            .h(px(28.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .border_color(transparent_black())
            .bg(if page == active {
                theme.selected
            } else {
                theme.content
            })
            .text_color(theme.foreground)
            .focus_visible(|style| style.border_color(theme.focus))
            .child(page.title())
    }
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        #[cfg(not(target_family = "wasm"))]
        cx.set_http_client(std::sync::Arc::new(
            reqwest_client::ReqwestClient::user_agent("Kinu Gallery")
                .expect("Gallery HTTP client must initialize"),
        ));
        crate::theme::install(cx).expect("Application theme must load");
        cx.text_system()
            .add_fonts(crate::component_catalog::font_bytes())
            .expect("Bundled Kinu fonts must load");
        cx.bind_keys([
            gpui::KeyBinding::new("tab", FocusNext, None),
            gpui::KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1000.0), px(740.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                        .detach();
                    Gallery::new()
                })
            },
        )
        .expect("Kinu gallery window must open");
        cx.activate(true);
    });
}

#[cfg(test)]
mod gallery_tests {
    use super::*;
    #[test]
    fn anatomies_embed_their_compiled_modules() {
        assert_eq!(
            GalleryPage::Button.docs().unwrap().anatomy,
            include_str!("previews/button/anatomy.rs")
        );
        assert_eq!(
            GalleryPage::StyledButton.docs().unwrap().anatomy,
            include_str!("previews/components/button/anatomy.rs")
        );
        let _ = crate::previews::button::anatomy::anatomy();
        let _ = crate::previews::form::anatomy::anatomy();
        let _ = crate::previews::toolbar::anatomy::anatomy();
        let _ = crate::previews::field::anatomy::anatomy();
        let _ = crate::previews::number_field::anatomy::anatomy();
        let _ = crate::previews::accordion::anatomy::anatomy();
        let _ = crate::previews::checkbox::anatomy::anatomy();
        let _ = crate::previews::checkbox_group::anatomy::anatomy();
        let _ = crate::previews::fieldset::anatomy::anatomy();
        let _ = crate::previews::slider::anatomy::anatomy();
        let _ = crate::previews::scroll_area::anatomy::anatomy();
        let _ = crate::previews::radio_group::anatomy::anatomy();
        let _ = crate::previews::input::anatomy::anatomy();
        let _ = crate::previews::toggle_group::anatomy::anatomy();
        let _ = crate::previews::avatar::anatomy::anatomy();
        let _ = crate::previews::meter::anatomy::anatomy();
        let _ = crate::previews::progress::anatomy::anatomy();
        let _ = crate::previews::toggle::anatomy::anatomy();
        let _ = crate::previews::separator::anatomy::anatomy();
        let _ = crate::previews::select::anatomy::anatomy();
        let _ = crate::previews::popover::anatomy::anatomy();
        let _ = crate::previews::dialog::anatomy::anatomy();
        let _ = crate::previews::combobox::anatomy::anatomy();
        let _ = crate::previews::autocomplete::anatomy::anatomy();
        let _ = crate::previews::preview_card::anatomy::anatomy();
        let _ = crate::previews::drawer::anatomy::anatomy();
        let _ = crate::previews::menu::anatomy::anatomy();
        let _ = crate::previews::menubar::anatomy::anatomy();
        let _ = crate::previews::navigation_menu::anatomy::anatomy();
        let _ = crate::previews::context_menu::anatomy::anatomy();
        let _ = crate::previews::toast::anatomy::anatomy();
        let _ = crate::previews::otp_field::anatomy::anatomy();
        let _ = crate::previews::tooltip::anatomy::anatomy();
        let _ = crate::previews::alert_dialog::anatomy::anatomy();
        let _ = crate::previews::tabs::anatomy::anatomy();
        let _ = crate::previews::switch::anatomy::anatomy();
        let _ = crate::previews::collapsible::anatomy::anatomy();
        let _ = crate::previews::components::button::anatomy::anatomy();
        assert_eq!(
            GalleryPage::StyledSeparator.docs().unwrap().anatomy,
            include_str!("previews/components/separator/anatomy.rs")
        );
        let _ = crate::previews::components::separator::anatomy::anatomy();
        assert_eq!(
            GalleryPage::StyledInput.docs().unwrap().anatomy,
            include_str!("previews/components/input/anatomy.rs")
        );
        let _ = crate::previews::components::input::anatomy::anatomy();
    }
    #[test]
    fn styled_examples_are_complete_copyable_view_files() {
        let docs = GalleryPage::StyledButton.docs().unwrap();
        assert_eq!(docs.previews.len(), 14);
        assert_eq!(
            docs.previews[0].source,
            include_str!("previews/components/button/demo.rs")
        );
        let environment = kinu_cli::SourceEnvironment::new("sera", "taupe", "theme", "ui").unwrap();
        let source = kinu_cli::component_sources(docs.manual.unwrap(), &environment)
            .unwrap()
            .remove(0);
        assert!(source.contains("fn default_style()"));
        assert!(source.contains("font_family(theme.font_sans.clone())"));
        assert!(!source.contains("include!("));
        for preview in docs.previews {
            assert!(preview.source.contains("impl Render for"));
            assert!(preview.source.contains("pub fn new() -> Self"));
            for forbidden in [
                "kinu_gallery",
                "component_catalog",
                "PreviewTheme",
                "PageTheme",
                ".debug_selector",
                "set_appearance",
                "RenderingDemo",
            ] {
                assert!(
                    !preview.source.contains(forbidden),
                    "{} contains {forbidden}",
                    preview.id
                );
            }
        }
    }
    #[test]
    fn input_styles_keep_their_field_metrics() {
        use crate::styled_input::{InputBorder, InputChrome, InputStyle};
        let styles: Vec<InputStyle> = (0..8).map(crate::component_catalog::input_style).collect();
        assert_eq!(
            crate::component_catalog::STYLE_NAMES,
            ["nova", "vega", "maia", "lyra", "mira", "luma", "sera", "rhea"]
        );
        let expected = [
            InputStyle {
                height: 32.0,
                padding_x: 10.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 1.0,
                ring_width: 3.0,
                ring_alpha: 0.5,
                shadow: false,
                fill_light: 0.0,
                fill_dark: 0.3,
                disabled_fill_light: Some(0.5),
                disabled_fill_dark: Some(0.8),
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Input,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 36.0,
                padding_x: 10.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 0.8,
                ring_width: 3.0,
                ring_alpha: 0.5,
                shadow: true,
                fill_light: 0.0,
                fill_dark: 0.3,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Input,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 36.0,
                padding_x: 12.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 2.6,
                ring_width: 3.0,
                ring_alpha: 0.5,
                shadow: false,
                fill_light: 0.3,
                fill_dark: 0.3,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Input,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 32.0,
                padding_x: 10.0,
                padding_y: 4.0,
                font_size: 12.0,
                line_height: 1.3333333333333333,
                radius_factor: 0.0,
                ring_width: 1.0,
                ring_alpha: 0.5,
                shadow: false,
                fill_light: 0.0,
                fill_dark: 0.3,
                disabled_fill_light: Some(0.5),
                disabled_fill_dark: Some(0.8),
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Input,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 28.0,
                padding_x: 8.0,
                padding_y: 2.0,
                font_size: 12.0,
                line_height: 1.625,
                radius_factor: 0.8,
                ring_width: 2.0,
                ring_alpha: 0.3,
                shadow: false,
                fill_light: 0.2,
                fill_dark: 0.3,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Input,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 36.0,
                padding_x: 12.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 2.2,
                ring_width: 3.0,
                ring_alpha: 0.3,
                shadow: false,
                fill_light: 0.5,
                fill_dark: 0.5,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Transparent,
                chrome: InputChrome::Field,
            },
            InputStyle {
                height: 40.0,
                padding_x: 0.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 0.0,
                ring_width: 0.0,
                ring_alpha: 0.0,
                shadow: false,
                fill_light: 0.0,
                fill_dark: 0.0,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.0,
                invalid_ring_dark: 0.0,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Transparent,
                chrome: InputChrome::Underline,
            },
            InputStyle {
                height: 32.0,
                padding_x: 10.0,
                padding_y: 4.0,
                font_size: 14.0,
                line_height: 1.4285714285714286,
                radius_factor: 1.8,
                ring_width: 3.0,
                ring_alpha: 0.3,
                shadow: false,
                fill_light: 0.5,
                fill_dark: 0.5,
                disabled_fill_light: None,
                disabled_fill_dark: None,
                invalid_ring_light: 0.2,
                invalid_ring_dark: 0.4,
                invalid_border_light: 1.0,
                invalid_border_dark: 0.5,
                border: InputBorder::Transparent,
                chrome: InputChrome::Field,
            },
        ];
        assert_eq!(styles.as_slice(), &expected);
    }
    #[test]
    fn styled_input_examples_are_complete_copyable_view_files() {
        let docs = GalleryPage::StyledInput.docs().unwrap();
        assert_eq!(docs.previews.len(), 3);
        let environment = kinu_cli::SourceEnvironment::new("sera", "taupe", "theme", "ui").unwrap();
        let source = kinu_cli::component_sources("input", &environment)
            .unwrap()
            .remove(0);
        assert!(source.contains("fn default_style()"));
        assert!(source.contains("InputChrome::Underline"));
        assert!(source.contains("height: 40.0"));
        assert!(!source.contains("include!("));
        for preview in docs.previews {
            assert!(preview.source.contains("impl Render for"));
            assert!(preview.source.contains("pub fn new() -> Self"));
            for forbidden in [
                "kinu_gallery",
                "component_catalog",
                "PreviewTheme",
                "PageTheme",
                ".debug_selector",
                "set_appearance",
                "RenderingDemo",
            ] {
                assert!(
                    !preview.source.contains(forbidden),
                    "{} contains {forbidden}",
                    preview.id
                );
            }
        }
    }
    #[gpui::test]
    fn offscreen_component_spinners_do_not_schedule_frames(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::StyledButton;
            gallery
        });
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| {
            assert_eq!(
                window.simulate_next_frame(cx),
                0,
                "Spinners below the documentation viewport must not keep the whole page drawing"
            );
        });
        assert!(cx.debug_bounds("styled-spinner-preview-scope").is_none());
        view.update(cx, |gallery, cx| {
            let document = gallery.document.as_ref().unwrap();
            let index = document.preview_index("styled-spinner-preview");
            document.list.scroll_to_reveal_item(index);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| {
            assert!(
                window.simulate_next_frame(cx) > 0,
                "Visible spinners must still animate"
            );
        });
    }

    struct InstallationScrollTest {
        inner: gpui::ScrollHandle,
        outer: gpui::ScrollHandle,
        observed_offset: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    }
    impl Render for InstallationScrollTest {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let inner = self.inner.clone();
            let observed_offset = self.observed_offset.clone();
            div()
                .size_full()
                .id("outer-docs")
                .overflow_y_scroll()
                .track_scroll(&self.outer)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(
                            Gallery::new()
                                .documentation_code(
                                    "installation-code",
                                    include_str!("../../../registry/button.rs"),
                                )
                                .max_h(px(360.))
                                .overflow_y_scroll()
                                .track_scroll(&self.inner)
                                .on_scroll(move |_, _, _| observed_offset.set(inner.offset().y)),
                        )
                        .child(div().h(px(900.)).flex_none()),
                )
        }
    }
    #[gpui::test]
    fn installation_manual_scrolls_inside_its_fixed_viewport(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let inner = gpui::ScrollHandle::new();
        let outer = gpui::ScrollHandle::new();
        let observed_offset = std::rc::Rc::new(std::cell::Cell::new(px(0.)));
        let (_, cx) = cx.add_window_view(|_, _| InstallationScrollTest {
            inner: inner.clone(),
            outer: outer.clone(),
            observed_offset: observed_offset.clone(),
        });
        cx.simulate_resize(size(px(700.), px(500.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            inner.max_offset().y > px(100.),
            "The full installed source must retain its natural content height: {:?}",
            inner.max_offset()
        );
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(350.), px(150.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-100.))),
            modifiers: gpui::Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(inner.offset().y < px(0.));
        assert_eq!(
            observed_offset.get(),
            inner.offset().y,
            "The viewport's observer must receive the consumed native offset before parent propagation stops"
        );
        assert_eq!(outer.offset().y, px(0.));
    }

    #[gpui::test]
    fn component_manual_keeps_its_state_and_consumes_nested_scroll(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::StyledButton;
            gallery
        });
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let (list, intro, api, preview_id) = cx.update(|_, cx| {
            let doc = view.read(cx).document.as_ref().unwrap();
            (
                doc.list.clone(),
                doc.index(DocumentPart::Introduction),
                doc.index(DocumentPart::Api),
                doc.previews["main-preview"].entity_id(),
            )
        });
        cx.update(|_, cx| {
            view.update(cx, |gallery, cx| {
                let doc = gallery.document.as_mut().unwrap();
                doc.installation.update(cx, |manual, cx| {
                    *manual = true;
                    cx.notify();
                });
                doc.list.remeasure_items(intro..intro + 1);
            })
        });
        list.scroll_to(gpui::ListOffset {
            item_ix: intro,
            offset_in_item: px(0.),
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let viewport = cx.debug_bounds("installation-code").unwrap();
        let text = cx.debug_bounds("installation-code-text").unwrap();
        let logical = list.logical_scroll_top();
        for (touch_phase, amount) in [
            (gpui::TouchPhase::Started, 0.),
            (gpui::TouchPhase::Moved, -120.),
            (gpui::TouchPhase::Moved, -120.),
        ] {
            cx.simulate_event(gpui::ScrollEvent {
                position: viewport.center(),
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(amount))),
                modifiers: Default::default(),
                touch_phase,
                source: gpui::ScrollSource::Pointer,
            });
        }
        assert_eq!(cx.debug_bounds("installation-code").unwrap(), viewport);
        assert!(cx.debug_bounds("installation-code-text").unwrap().top() < text.top());
        assert_eq!(list.logical_scroll_top().item_ix, logical.item_ix);
        assert_eq!(
            list.logical_scroll_top().offset_in_item,
            logical.offset_in_item
        );
        list.scroll_to_reveal_item(api);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        list.scroll_to(gpui::ListOffset {
            item_ix: intro,
            offset_in_item: px(0.),
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_resize(size(px(900.), px(740.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|_, cx| {
            let doc = view.read(cx).document.as_ref().unwrap();
            assert!(
                *doc.installation.read(cx),
                "Manual tab must survive unmounting and resizing"
            );
            assert_eq!(doc.manual_sources.len(), 1);
            assert_eq!(
                doc.previews["main-preview"].entity_id(),
                preview_id,
                "Preview entities must retain identity offscreen"
            );
        });
        assert!(cx.debug_bounds("installation-code").unwrap().size.height <= px(360.));
    }

    #[gpui::test]
    fn focused_document_section_remains_mounted_offscreen(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::StyledButton;
            gallery
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let list = cx.update(|w, cx| {
            let doc = view.read(cx).document.as_ref().unwrap();
            let focus = doc.focus[doc.index(DocumentPart::MainPreview)].clone();
            let list = doc.list.clone();
            w.focus(&focus, cx);
            list
        });
        list.scroll_to(gpui::ListOffset {
            item_ix: 10,
            offset_in_item: px(0.),
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("main-preview-scope").is_some(),
            "Focused item must remain mounted for keyboard dispatch"
        );
        cx.update(|w, cx| {
            let doc = view.read(cx).document.as_ref().unwrap();
            assert!(doc.focus[doc.index(DocumentPart::MainPreview)].is_focused(w));
        });
    }

    #[gpui::test]
    fn single_long_source_line_wraps_within_documentation_code(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        struct LongSource;
        impl Render for LongSource {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(240.))
                    .child(Gallery::new().documentation_code("long-code", &"word ".repeat(80)))
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| LongSource);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let viewport = cx.debug_bounds("long-code").unwrap();
        let text = cx.debug_bounds("long-code-text").unwrap();
        assert!(text.size.width <= viewport.size.width);
        assert!(
            text.size.height > px(60.),
            "A single line must wrap, independently of newlines"
        );
    }

    #[gpui::test]
    fn virtual_document_preserves_page_padding_on_resize(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (_, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::StyledButton;
            gallery
        });
        for width in [1000., 900.] {
            cx.simulate_resize(size(px(width), px(740.)));
            cx.update(|w, cx| w.draw(cx).clear(cx));
            let title = cx.debug_bounds("gallery-title").unwrap();
            let preview = cx.debug_bounds("main-preview-scope").unwrap();
            assert_eq!(title.left(), px(SIDEBAR_WIDTH + DOCUMENT_PADDING));
            assert_eq!(preview.left(), title.left() + px(1.));
            assert_eq!(preview.right(), px(width - DOCUMENT_PADDING - 1.));
            assert!(title.top() >= px(DOCUMENT_PADDING));
        }
    }

    #[gpui::test]
    fn scrolling_does_not_rebuild_offscreen_example_cards(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::StyledButton;
            gallery
        });
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let visible_before = cx.debug_bounds("main-preview-scope").unwrap();
        let main_builds =
            cx.update(|_, cx| view.read(cx).preview_card_builds.borrow()["main-preview"]);
        let before = cx.update(|_, cx| {
            *view
                .read(cx)
                .preview_card_builds
                .borrow()
                .get("styled-spinner-preview")
                .unwrap()
        });
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(900.), px(500.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-8.))),
            modifiers: gpui::Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        assert!(
            cx.debug_bounds("main-preview-scope").unwrap().top() < visible_before.top(),
            "The page must actually scroll"
        );
        assert!(
            cx.update(|_, cx| view.read(cx).preview_card_builds.borrow()["main-preview"])
                > main_builds,
            "Visible cards must be rebuilt"
        );
        let after = cx.update(|_, cx| {
            *view
                .read(cx)
                .preview_card_builds
                .borrow()
                .get("styled-spinner-preview")
                .unwrap()
        });
        assert_eq!(
            after, before,
            "An offscreen example must not be rebuilt when only the scroll offset changes"
        );
    }

    #[gpui::test]
    fn copying_button_source_uses_the_entire_independent_file(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (_, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::Button;
            gallery
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let header = cx.debug_bounds("main-preview-source-header").unwrap();
        cx.simulate_click(
            point(header.right() - px(30.), header.center().y),
            gpui::Modifiers::default(),
        );
        cx.update(|_, cx| {
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().unwrap(),
                crate::previews::button::BASIC_SOURCE
            )
        });
    }

    #[gpui::test]
    fn header_focus_uses_documentation_outline_without_component_surface(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| Gallery::new());
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        let center = point(px(290.), px(32.));
        cx.simulate_mouse_move(center, None, gpui::Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, _| {
            let scale = w.scale_factor();
            assert!(
                !w.painted_quads()
                    .iter()
                    .any(|q| q.bounds.center().y.0 / scale < 64.
                        && q.bounds.size.height.0 / scale == 32.),
                "Header hover must not paint a styled component surface"
            );
        });
        cx.simulate_click(center, gpui::Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).page, GalleryPage::StyledButton);
            assert!(w.painted_shadows().is_empty());
        });
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            view.update(cx, |v, cx| {
                v.set_theme_mode(mode, cx);
                cx.notify();
            });
            cx.simulate_keystrokes("shift-tab");
            cx.update(|w, cx| {
                w.focus_prev(cx);
                w.draw(cx).clear(cx);
            });
            cx.update(|w, _| {
                let scale = w.scale_factor();
                assert!(w.painted_shadows().is_empty());
                let outline = w
                    .painted_quads()
                    .into_iter()
                    .find(|q| {
                        q.bounds.center().y.0 / scale < 64. && q.border_widths.top.0 / scale == 2.
                    })
                    .expect("Header keyboard focus outline");
                assert_eq!(
                    outline.border_color,
                    gpui::Hsla::from(PageTheme::new(mode == ThemeMode::Dark).focus)
                );
                assert_eq!(
                    outline.background.as_solid().unwrap().a,
                    0.,
                    "Outline must not fill a transparent control"
                );
                assert_eq!(outline.bounds.size.height.0 / scale, 34.);
                assert_eq!(outline.corner_radii.top_left.0 / scale, 7.);
            });
            cx.simulate_click(center, gpui::Modifiers::default());
            cx.update(|w, cx| w.draw(cx).clear(cx));
            assert!(cx.update(|w, _| w.painted_shadows().is_empty()));
        }
    }

    #[gpui::test]
    fn button_label_layout_is_centered(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        struct Probe;
        impl Render for Probe {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .debug_selector(|| "button-box".into())
                    .w(px(100.))
                    .h(px(40.))
                    .child(
                        kinu_ui::Button::new("button")
                            .w_full()
                            .h_full()
                            .px_4()
                            .border_2()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(".SystemUIFont")
                            .text_size(px(14.))
                            .child(div().debug_selector(|| "button-label".into()).child("Save")),
                    )
            }
        }
        let (_, cx) = cx.add_window_view(|_, _| Probe);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let button = cx.debug_bounds("button-box").unwrap();
        let label = cx.debug_bounds("button-label").unwrap();
        assert!(
            (button.center().x - label.center().x).abs() <= px(0.5),
            "Horizontal centers: {button:?} / {label:?}"
        );
        assert!(
            (button.center().y - label.center().y).abs() <= px(0.5),
            "Vertical centers: {button:?} / {label:?}"
        );
    }
    #[gpui::test]
    fn component_documentation_sections_and_code_expansion(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| Gallery::new());
        for page in GalleryPage::COMPONENTS
            .into_iter()
            .chain(GalleryLayer::Components.pages())
        {
            cx.update(|window, cx| {
                view.update(cx, |demo, cx| {
                    demo.page = page;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
            });
            if page.layer() == GalleryLayer::Components {
                let (list, intro, api) = cx.update(|_, cx| {
                    let gallery = view.read(cx);
                    let document = gallery.document.as_ref().unwrap();
                    (
                        document.list.clone(),
                        document.index(DocumentPart::Introduction),
                        document.index(DocumentPart::Api),
                    )
                });
                assert!(intro < api);
                list.scroll_to_reveal_item(intro);
                cx.update(|w, cx| w.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds("docs-guidelines").unwrap().top()
                        < cx.debug_bounds("docs-anatomy").unwrap().top()
                );
                assert!(cx.debug_bounds("docs-examples").is_some());
                list.scroll_to_reveal_item(api);
                cx.update(|w, cx| w.draw(cx).clear(cx));
                assert!(cx.debug_bounds("docs-api").is_some());
                list.scroll_to(gpui::ListOffset {
                    item_ix: 1,
                    offset_in_item: px(0.),
                });
                cx.update(|w, cx| w.draw(cx).clear(cx));
                let before = cx
                    .debug_bounds("main-preview-source-viewport")
                    .unwrap()
                    .size
                    .height;
                let toggle = cx.debug_bounds("main-preview-source-toggle").unwrap();
                cx.simulate_click(
                    point(toggle.right() - px(40.), toggle.center().y),
                    gpui::Modifiers::default(),
                );
                cx.update(|w, cx| w.draw(cx).clear(cx));
                let expanded = cx
                    .debug_bounds("main-preview-source-viewport")
                    .unwrap()
                    .size
                    .height;
                assert!(expanded > before);
                list.scroll_to_reveal_item(api);
                cx.update(|w, cx| w.draw(cx).clear(cx));
                list.scroll_to(gpui::ListOffset {
                    item_ix: 1,
                    offset_in_item: px(0.),
                });
                cx.update(|w, cx| w.draw(cx).clear(cx));
                assert_eq!(
                    cx.debug_bounds("main-preview-source-viewport")
                        .unwrap()
                        .size
                        .height,
                    expanded
                );
                continue;
            }
            let guidelines = cx.debug_bounds("docs-guidelines");
            let anatomy = cx.debug_bounds("docs-anatomy").unwrap();
            let api = cx.debug_bounds("docs-api").unwrap();
            assert_eq!(
                guidelines.is_some(),
                !page.docs().unwrap().guidelines.is_empty()
            );
            if let Some(guidelines) = guidelines {
                assert!(guidelines.top() < anatomy.top());
            }
            assert!(anatomy.top() < api.top());
            assert_eq!(
                cx.debug_bounds("docs-examples").is_some(),
                page.docs().unwrap().previews.len() > 1 || page.docs().unwrap().example.is_some()
            );
            let toggle = cx.debug_bounds("main-preview-source-toggle").unwrap();
            let viewport = cx.update(|window, _| window.viewport_size());
            if toggle.bottom() > viewport.height {
                cx.simulate_event(gpui::ScrollEvent {
                    position: point(viewport.width - px(8.), viewport.height - px(20.)),
                    delta: gpui::ScrollDelta::Pixels(point(
                        px(0.),
                        viewport.height - toggle.bottom() - px(40.),
                    )),
                    modifiers: gpui::Modifiers::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                    source: gpui::ScrollSource::Pointer,
                });
                cx.update(|window, cx| window.draw(cx).clear(cx));
            }
            let anatomy = cx.debug_bounds("docs-anatomy").unwrap();
            let toggle = cx.debug_bounds("main-preview-source-toggle").unwrap();
            cx.simulate_click(
                point(toggle.right() - px(40.), toggle.center().y),
                gpui::Modifiers::default(),
            );
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            assert!(
                cx.debug_bounds("docs-anatomy").unwrap().top() > anatomy.top(),
                "{} source toggle at {toggle:?}, Anatomy before {anatomy:?}, after {:?}",
                page.title(),
                cx.debug_bounds("docs-anatomy")
            );
        }
    }
    #[gpui::test]
    fn preview_geometry_matches_reference_dimensions(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| Gallery::new());
        for (page, selector, width, height) in [
            (GalleryPage::Fieldset, "preview-fieldset", 256., 169.),
            (GalleryPage::ScrollArea, "preview-scroll-area", 384., 136.),
        ] {
            view.update(cx, |demo, cx| {
                demo.page = page;
                cx.notify();
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
            let scope = cx
                .debug_bounds("main-preview-scope")
                .expect("Preview scope");
            let bounds = cx.update(|window, _| {
                let scale = window.scale_factor();
                let mut framed_parts = window.painted_quads().into_iter().filter(|quad| {
                    let center = point(
                        px(quad.bounds.center().x.0 / scale),
                        px(quad.bounds.center().y.0 / scale),
                    );
                    !quad.border_color.is_transparent()
                        && (quad.border_widths.top.0 > 0. || quad.border_widths.bottom.0 > 0.)
                        && quad.bounds.size.width.0 == width * scale
                        && scope.contains(&center)
                });
                let first = framed_parts.next().expect("Framed preview content");
                let extent =
                    framed_parts.fold(first.bounds, |bounds, part| bounds.union(&part.bounds));
                size(
                    px(extent.size.width.0 / scale),
                    px(extent.size.height.0 / scale),
                )
            });
            assert_eq!(bounds, size(px(width), px(height)), "{selector}");
        }
    }
    #[test]
    fn portable_preview_definitions_have_unique_ids_and_complete_sources() {
        for page in GalleryPage::COMPONENTS
            .into_iter()
            .chain(GalleryLayer::Components.pages())
        {
            let definitions = page.docs().unwrap().previews;
            let mut ids = std::collections::HashSet::new();
            for definition in definitions {
                assert!(
                    ids.insert(definition.id),
                    "duplicate preview id on {}",
                    page.title()
                );
                assert!(!definition.source.trim().is_empty());
                assert!(definition.max_width > 0.);
            }
            if let Some(hero) = definitions.first() {
                assert_eq!(hero.id, "main-preview");
            }
        }
    }

    #[test]
    fn explicit_modes_override_system_appearance() {
        use gpui::WindowAppearance::*;
        assert_eq!(ThemeMode::System.color_scheme(), None);
        assert_eq!(
            ThemeMode::Light.color_scheme(),
            Some(kinu_ui::ColorScheme::Light)
        );
        assert_eq!(
            ThemeMode::Dark.color_scheme(),
            Some(kinu_ui::ColorScheme::Dark)
        );
        assert_eq!(ThemeMode::System.next().next().next(), ThemeMode::System);
        assert_eq!(ThemeMode::System.native_appearance(), None);
        assert_eq!(ThemeMode::Light.native_appearance(), Some(Light));
        assert_eq!(ThemeMode::Dark.native_appearance(), Some(Dark));
    }
    #[gpui::test]
    fn theme_switch_keeps_preview_instance(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut gallery = Gallery::new();
            gallery.page = GalleryPage::Toggle;
            gallery
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let preview = view.read_with(cx, |gallery, _| {
            gallery.document.as_ref().unwrap().previews["main-preview"].entity_id()
        });
        for mode in [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System] {
            cx.update(|window, cx| {
                view.update(cx, |demo, cx| {
                    demo.set_theme_mode(mode, cx);
                    cx.notify();
                });
                window.draw(cx).clear(cx);
                let demo = view.read(cx);
                let expected = PreviewTheme::new(
                    mode.color_scheme()
                        .unwrap_or_else(|| window.appearance().into())
                        == kinu_ui::ColorScheme::Dark,
                );
                assert_eq!(demo.preview_theme.background, expected.background);
                assert_eq!(
                    demo.document.as_ref().unwrap().previews["main-preview"].entity_id(),
                    preview
                );
            });
        }
    }
    #[gpui::test]
    fn documentation_bounces_without_moving_sidebar(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (_, cx) = cx.add_window_view(|_, _| Gallery::new());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let title = cx.debug_bounds("gallery-title").unwrap();
        let sidebar = cx.debug_bounds("gallery-brand").unwrap();
        let position = point(px(600.), px(200.));
        for (touch_phase, amount) in [
            (gpui::TouchPhase::Started, 0.),
            (gpui::TouchPhase::Moved, 100.),
        ] {
            cx.simulate_event(gpui::ScrollEvent {
                position,
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(amount))),
                modifiers: gpui::Modifiers::default(),
                touch_phase,
                source: gpui::ScrollSource::Pointer,
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
        }
        let pulled = cx.debug_bounds("gallery-title").unwrap();
        assert!(
            pulled.origin.y > title.origin.y,
            "Documentation stayed clamped at the top edge: {:?} -> {:?}",
            title.origin.y,
            pulled.origin.y
        );
        assert_eq!(cx.debug_bounds("gallery-brand").unwrap(), sidebar);
    }
    #[gpui::test]
    fn navigation_scrolls_independently_with_a_fixed_brand(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (_, cx) = cx.add_window_view(|_, _| Gallery::new());
        cx.simulate_resize(size(px(1024.), px(600.)));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
        });
        let heading = cx.debug_bounds("gallery-components-heading").unwrap();
        let brand = cx.debug_bounds("gallery-brand").unwrap();
        let title = cx.debug_bounds("gallery-title").unwrap();
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(140.), px(400.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-180.))),
            modifiers: gpui::Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
        });
        assert!(
            cx.debug_bounds("gallery-components-heading")
                .unwrap()
                .origin
                .y
                < heading.origin.y
        );
        assert_eq!(cx.debug_bounds("gallery-brand").unwrap(), brand);
        assert_eq!(cx.debug_bounds("gallery-title").unwrap(), title);
    }
    #[gpui::test]
    fn code_wraps_without_horizontal_scrolling_or_vertical_parent_motion(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (_, cx) = cx.add_window_view(|_, _| {
            let mut demo = Gallery::new();
            demo.page = GalleryPage::ScrollArea;
            demo
        });
        cx.simulate_resize(size(px(900.), px(740.)));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let source = cx.debug_bounds("main-preview-source-line").unwrap();
        let title = cx.debug_bounds("gallery-title").unwrap();
        let sidebar = cx.debug_bounds("gallery-brand").unwrap();
        let viewport = cx.debug_bounds("main-preview-source-viewport").unwrap();
        assert!(source.size.width <= viewport.size.width);
        assert!(
            source.size.height > px(21.),
            "The long source line must actually wrap"
        );
        let position = viewport.center();
        for (touch_phase, amount) in [
            (gpui::TouchPhase::Started, 0.),
            (gpui::TouchPhase::Moved, 100.),
        ] {
            cx.simulate_event(gpui::ScrollEvent {
                position,
                delta: gpui::ScrollDelta::Pixels(point(px(amount), px(0.))),
                modifiers: gpui::Modifiers::default(),
                touch_phase,
                source: gpui::ScrollSource::Pointer,
            });
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
        }
        let pulled = cx.debug_bounds("main-preview-source-line").unwrap();
        assert_eq!(
            pulled, source,
            "Horizontal input must not move wrapped code"
        );
        assert_eq!(pulled.origin.y, source.origin.y);
        assert_eq!(
            cx.debug_bounds("main-preview-source-viewport").unwrap(),
            viewport
        );
        assert_eq!(cx.debug_bounds("gallery-title").unwrap(), title);
        assert_eq!(cx.debug_bounds("gallery-brand").unwrap(), sidebar);
    }
    #[gpui::test]
    fn form_pointer_click_transfers_focus_to_dynamic_field_option(cx: &mut gpui::TestAppContext) {
        struct DynamicForm {
            value: gpui::SharedString,
            additional: bool,
            invalid: bool,
            actions: kinu_ui::FormActions,
        }
        impl Render for DynamicForm {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let form = kinu_ui::Form::new("dynamic-form")
                    .actions(&self.actions)
                    .validation_mode(kinu_ui::FieldValidationMode::OnBlur)
                    .flex()
                    .flex_col()
                    .child(
                        kinu_ui::Field::new(
                            "homepage-field",
                            kinu_ui::Input::new("homepage", self.value.clone())
                                .w(px(256.))
                                .h(px(32.))
                                .border_1()
                                .border_color(rgb(0))
                                .on_change(cx.listener(
                                    |this, value: &gpui::SharedString, _, cx| {
                                        this.value = value.clone();
                                        cx.notify();
                                    },
                                )),
                        )
                        .name("homepage")
                        .label(kinu_ui::FieldLabel::new("Homepage"))
                        .validate(|value| {
                            if value == "bad" {
                                vec!["Invalid value".into()]
                            } else {
                                Vec::new()
                            }
                        })
                        .on_state_change(cx.listener(|this, state: &kinu_ui::FieldState, _, cx| {
                            this.invalid = state.invalid();
                            cx.notify();
                        }))
                        .flex()
                        .flex_col(),
                    )
                    .when(self.additional, |form| {
                        form.child(
                            kinu_ui::Field::new("extra-field", kinu_ui::Input::new("extra", ""))
                                .name("extra")
                                .label(kinu_ui::FieldLabel::new("Extra")),
                        )
                    });
                div()
                    .id("dynamic-preview")
                    .debug_selector(|| "main-preview-scope".into())
                    .w(px(256.))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .child(form)
                    .child(
                        kinu_ui::Checkbox::new(
                            "additional-option",
                            if self.additional {
                                kinu_ui::CheckState::Checked
                            } else {
                                kinu_ui::CheckState::Unchecked
                            },
                        )
                        .size(px(16.))
                        .border_1()
                        .border_color(rgb(0))
                        .accessibility_label("Additional field")
                        .on_change(cx.listener(
                            |this, value: &kinu_ui::CheckState, _, cx| {
                                this.additional = *value == kinu_ui::CheckState::Checked;
                                cx.notify();
                            },
                        )),
                    )
            }
        }
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| DynamicForm {
            value: "".into(),
            additional: false,
            invalid: false,
            actions: kinu_ui::FormActions::new(),
        });
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let control_center = |cx: &mut gpui::VisualTestContext, width: f32, height: f32| {
            let scope = cx.debug_bounds("main-preview-scope").unwrap();
            cx.update(|window, _| {
                let scale = window.scale_factor();
                let quad = window
                    .painted_quads()
                    .into_iter()
                    .find(|q| {
                        let center = point(
                            px(q.bounds.center().x.0 / scale),
                            px(q.bounds.center().y.0 / scale),
                        );
                        q.border_widths.top.0 > 0.
                            && q.bounds.size.width.0 / scale == width
                            && q.bounds.size.height.0 / scale == height
                            && scope.contains(&center)
                    })
                    .expect("control geometry inside the preview");
                point(
                    px(quad.bounds.center().x.0 / scale),
                    px(quad.bounds.center().y.0 / scale),
                )
            })
        };
        let input = control_center(cx, 256., 32.);
        cx.simulate_click(input, gpui::Modifiers::default());
        cx.run_until_parked();
        cx.simulate_input("bad");
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        let before = cx.update(|w, cx| {
            assert_eq!(view.read(cx).value, "bad");
            w.focused(cx).expect("Input must have focus")
        });
        let checkbox = control_center(cx, 16., 16.);
        cx.simulate_click(checkbox, gpui::Modifiers::default());
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        cx.update(|w, cx| {
            assert!(view.read(cx).additional);
            assert!(
                view.read(cx).invalid,
                "Leaving the edited field must validate it"
            );
            assert_ne!(
                w.focused(cx).as_ref(),
                Some(&before),
                "Option must receive pointer focus"
            );
        });
    }
    #[test]
    fn component_search_matches_names_ignoring_case_spaces_and_separators() {
        assert_eq!(
            GalleryPage::search_results("  Radio-Group ", GalleryLayer::Primitives.pages()),
            vec![GalleryPage::RadioGroup]
        );
        assert_eq!(
            GalleryPage::search_results("CHECKBOX", GalleryLayer::Primitives.pages()),
            vec![GalleryPage::Checkbox, GalleryPage::CheckboxGroup]
        );
        assert_eq!(
            GalleryPage::search_results("render", GalleryLayer::Primitives.pages()),
            vec![GalleryPage::Rendering]
        );
        assert_eq!(
            GalleryPage::search_results("  ", GalleryLayer::Primitives.pages()).len(),
            GalleryPage::COMPONENTS.len() + 1
        );
        assert!(
            GalleryPage::search_results("not-a-component", GalleryLayer::Primitives.pages())
                .is_empty()
        );
    }
    #[gpui::test]
    fn search_input_opens_results_and_escape_restores_navigation_without_losing_preview_instance(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| crate::theme::install(cx).expect("Valid gallery theme"));
        let (view, cx) = cx.add_window_view(|_, _| {
            let mut demo = Gallery::new();
            demo.page = GalleryPage::Toggle;
            demo
        });
        cx.simulate_resize(size(px(1000.), px(740.)));
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        let preview = view.read_with(cx, |gallery, _| {
            gallery.document.as_ref().unwrap().previews["main-preview"].entity_id()
        });
        let search = cx.debug_bounds("gallery-search").unwrap();
        cx.simulate_click(search.center(), gpui::Modifiers::default());
        cx.simulate_input("not-a-component");
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        assert!(cx.debug_bounds("gallery-search-empty").is_some());
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| {
            let v = view.read(cx);
            assert!(v.page == GalleryPage::Toggle);
            assert_eq!(
                v.document.as_ref().unwrap().previews["main-preview"].entity_id(),
                preview
            );
        });
        cx.simulate_keystrokes("escape");
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        assert!(cx.debug_bounds("gallery-search-empty").is_none());
        cx.update(|_, cx| assert!(view.read(cx).component_search.is_empty()));
        cx.simulate_input("radio group");
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        cx.simulate_keystrokes("enter");
        for _ in 0..3 {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        cx.update(|_, cx| {
            let v = view.read(cx);
            assert!(v.page == GalleryPage::RadioGroup);
        });
        assert_eq!(cx.debug_bounds("gallery-search").unwrap(), search);
    }
}
