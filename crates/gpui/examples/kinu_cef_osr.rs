#[cfg(any(target_os = "linux", target_os = "windows"))]
mod probe {
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };

    use cef::{self, rc::Rc, *};
    use gpui::{
        self, Bounds, Corners, IntoElement, Pixels, RenderImage, WindowBounds, WindowOptions,
        canvas, div, fill, point, prelude::*, px, rgb, size,
    };

    const WIDTH: i32 = 560;
    const HEIGHT: i32 = 400;
    type LatestFrame = Arc<Mutex<Option<Arc<RenderImage>>>>;

    wrap_render_handler! {
        struct PageRenderer { latest: LatestFrame }
        impl RenderHandler {
            fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
                if let Some(rect) = rect {
                    *rect = Rect { x: 0, y: 0, width: WIDTH, height: HEIGHT };
                }
            }

            fn on_paint(&self, _browser: Option<&mut Browser>, kind: PaintElementType,
                _dirty: Option<&[Rect]>, buffer: *const u8, width: i32, height: i32) {
                if kind != PaintElementType::VIEW || buffer.is_null() || width <= 0 || height <= 0 {
                    return;
                }
                // CEF supplies width * height BGRA pixels for the duration of this callback.
                let length = width as usize * height as usize * 4;
                let pixels = unsafe { std::slice::from_raw_parts(buffer, length) }.to_vec();
                let image = image::RgbaImage::from_raw(width as u32, height as u32, pixels)
                    .expect("CEF returned a complete BGRA frame");
                *self.latest.lock().expect("CEF frame lock") =
                    Some(Arc::new(RenderImage::new([image::Frame::new(image)])));
            }
        }
    }

    wrap_client! {
        struct PageClient { renderer: RenderHandler }
        impl Client {
            fn render_handler(&self) -> Option<RenderHandler> {
                Some(self.renderer.clone())
            }
        }
    }

    fn toggle_bounds() -> Bounds<Pixels> {
        Bounds::new(point(px(260.0), px(90.0)), size(px(165.0), px(36.0)))
    }

    struct Demo {
        browser: Browser,
        frame: Option<Arc<RenderImage>>,
        blur: bool,
    }

    impl Demo {
        fn click_page(&self, position: gpui::Point<Pixels>, released: bool) {
            if toggle_bounds().contains(&position) {
                return;
            }
            let event = cef::MouseEvent {
                x: f32::from(position.x) as i32,
                y: f32::from(position.y) as i32,
                modifiers: 0,
            };
            let host = self.browser.host().expect("CEF browser host");
            host.send_mouse_move_event(Some(&event), 0);
            host.send_mouse_click_event(
                Some(&event),
                MouseButtonType::LEFT,
                i32::from(released),
                1,
            );
        }
    }

    impl gpui::Render for Demo {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let frame = self.frame.clone();
            let blur = self.blur;
            let toggle = toggle_bounds();
            div()
                .size_full()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|demo, event: &gpui::MouseDownEvent, _, _| {
                        demo.click_page(event.position, false);
                    }),
                )
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|demo, event: &gpui::MouseUpEvent, _, _| {
                        demo.click_page(event.position, true);
                    }),
                )
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, _| {
                            if let Some(frame) = frame {
                                window
                                    .paint_image(
                                        bounds,
                                        bounds,
                                        Corners::default(),
                                        frame,
                                        0,
                                        false,
                                    )
                                    .expect("paint CEF image");
                            }
                            if blur {
                                let blur_bounds = Bounds::new(
                                    point(px(220.0), px(90.0)),
                                    size(px(245.0), px(225.0)),
                                );
                                window.paint_backdrop_blur(
                                    blur_bounds,
                                    Corners::all(px(10.0)),
                                    px(4.0),
                                );
                            }
                            window.paint_quad(fill(
                                toggle,
                                rgb(if blur { 0xaf278a } else { 0x169968 }),
                            ));
                        },
                    )
                    .size_full(),
                )
                .child(
                    div()
                        .id("blur-toggle")
                        .absolute()
                        .left(toggle.origin.x)
                        .top(toggle.origin.y)
                        .w(toggle.size.width)
                        .h(toggle.size.height)
                        .block_mouse_except_scroll()
                        .on_click(cx.listener(|demo, _, _, cx| {
                            demo.blur = !demo.blur;
                            eprintln!("Kinu blur enabled: {}", demo.blur);
                            cx.notify();
                        })),
                )
        }
    }

    pub fn run() {
        env_logger::init();
        let args = cef::args::Args::new();
        let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
        let subprocess =
            cef::execute_process(Some(args.as_main_args()), None, std::ptr::null_mut());
        if subprocess >= 0 {
            std::process::exit(subprocess);
        }
        let settings = Settings {
            windowless_rendering_enabled: 1,
            no_sandbox: 1,
            ..Settings::default()
        };
        assert_eq!(
            cef::initialize(
                Some(args.as_main_args()),
                Some(&settings),
                None,
                std::ptr::null_mut()
            ),
            1
        );
        gpui_platform::application().run(|cx: &mut gpui::App| {
            let latest: LatestFrame = Arc::default();
            let renderer = PageRenderer::new(latest.clone());
            let mut client = PageClient::new(renderer);
            let url = std::env::var("KINU_CEF_PAGE").expect("KINU_CEF_PAGE URL");
            let browser = cef::browser_host_create_browser_sync(
                Some(&WindowInfo::default().set_as_windowless(Default::default())),
                Some(&mut client),
                Some(&CefString::from(url.as_str())),
                Some(&BrowserSettings::default()),
                None,
                None,
            )
            .expect("create off-screen CEF browser");
            let bounds = Bounds::centered(None, size(px(WIDTH as f32), px(HEIGHT as f32)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    is_resizable: false,
                    ..WindowOptions::default()
                },
                |window, cx| {
                    window.set_window_title("Kinu CEF OSR");
                    cx.new(|cx| {
                        cx.spawn(async move |demo, cx| {
                            loop {
                                cx.background_executor()
                                    .timer(Duration::from_millis(10))
                                    .await;
                                cef::do_message_loop_work();
                                if let Some(frame) = latest.lock().expect("CEF frame lock").take() {
                                    if demo
                                        .update(cx, |demo: &mut Demo, cx| {
                                            if let Some(previous) = demo.frame.replace(frame) {
                                                cx.drop_image(previous, None);
                                            } else {
                                                eprintln!("Received first CEF frame");
                                            }
                                            cx.notify();
                                        })
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                            }
                        })
                        .detach();
                        Demo {
                            browser,
                            frame: None,
                            blur: true,
                        }
                    })
                },
            )
            .expect("open CEF probe window");
            cx.activate(true);
        });
        cef::shutdown();
    }
}

fn main() {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    probe::run();
}
