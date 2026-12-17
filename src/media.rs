use crate::lang::tr;
use crate::{config::PORT, Context, Result};
use gst::prelude::*;
use gst_app::{AppSink, AppSrc};
use std::{
    net::Ipv4Addr,
    process::Command,
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub struct Frame {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
impl Frame {
    pub fn read(sample: &gst::Sample) -> Result<Self> {
        let s = sample
            .caps()
            .and_then(|c| c.structure(0))
            .ok_or(tr("Missing video format.", "没有视频格式"))?;
        let (w, h) = (
            s.get::<i32>("width")? as usize,
            s.get::<i32>("height")? as usize,
        );
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            return Err(tr("Invalid frame size.", "画面尺寸异常").into());
        }
        let data = sample
            .buffer()
            .ok_or(tr("Missing video data.", "没有视频数据"))?
            .map_readable()?;
        let stride = (w * 3 + 3) & !3;
        if data.len() < stride * h {
            return Err(tr("Incomplete video frame.", "视频帧不完整").into());
        }
        let mut pixels = Vec::with_capacity(w * h * 3);
        for row in data.chunks_exact(stride).take(h) {
            pixels.extend_from_slice(&row[..w * 3])
        }
        Ok(Self {
            pixels,
            width: w as u32,
            height: h as u32,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    TestPattern,
    Safari,
    Moblin,
    LoopbackTest,
}

pub struct Video {
    pub pipeline: gst::Pipeline,
    preview: AppSink,
    bus: gst::Bus,
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
const PREVIEW:&str="videoconvert ! video/x-raw,format=RGB ! appsink name=view sync=false max-buffers=1 drop=true async=false";
impl Video {
    fn new(description: &str) -> Result<Self> {
        let pipeline = gst::parse::launch(description)?
            .downcast::<gst::Pipeline>()
            .map_err(|_| tr("Could not create the video pipeline.", "无法建立视频管线"))?;
        let preview = pipeline
            .by_name("view")
            .ok_or(tr("Missing preview component.", "缺少预览组件"))?
            .downcast::<AppSink>()
            .map_err(|_| tr("Preview unavailable.", "预览组件不可用"))?;
        let bus = pipeline
            .bus()
            .ok_or(tr("Video message bus unavailable.", "视频消息总线不可用"))?;
        Ok(Self {
            pipeline,
            preview,
            bus,
        })
    }
    pub fn screen() -> Result<(Self, AppSrc)> {
        let player = Self::new(&format!(
            "appsrc name=video is-live=true format=time do-timestamp=true block=true max-bytes=4194304 \
             ! h265parse ! avdec_h265 max-threads=3 ! videoflip name=turn ! videoscale \
             ! video/x-raw,width=(int)[1,1440],height=(int)[1,1440],pixel-aspect-ratio=1/1 ! {PREVIEW}"
        ))?;
        let src = player
            .pipeline
            .by_name("video")
            .unwrap()
            .downcast::<AppSrc>()
            .unwrap();
        player.play()?;
        Ok((player, src))
    }
    fn play(&self) -> Result<()> {
        self.pipeline.set_state(gst::State::Playing).map_err(|_| {
            tr(
                "Video failed to start. Check ports, PipeWire and GStreamer.",
                "无法启动视频，请检查端口占用、PipeWire 及 GStreamer 组件",
            )
        })?;
        Ok(())
    }
    pub fn camera(ip: Ipv4Addr, key: &str, source: Source) -> Result<Self> {
        let test = source == Source::LoopbackTest;
        let pattern = source == Source::TestPattern;
        let src = if source == Source::Safari {
            "appsrc name=browser is-live=true do-timestamp=true format=time max-buffers=2 leaky-type=downstream caps=image/jpeg,framerate=0/1 ! jpegdec".to_owned()
        } else if pattern {
            "videotestsrc is-live=true pattern=smpte".to_owned()
        } else {
            format!(
                "srtsrc name=wifi mode=listener localaddress={ip} localport={PORT} latency=120 pbkeylen=16 \
                 ! tsdemux latency=60 ! video/x-h264 ! queue ! h264parse ! avdec_h264 max-threads=3"
            )
        };
        let node = if test {
            "iphone-desk-test"
        } else {
            "iphone-desk"
        };
        let label = if test || pattern {
            "Desk-Test"
        } else {
            "iPhone-Desk"
        };
        let q = "queue max-size-buffers=2 leaky=downstream";
        let mut desc = format!(
            "{src} ! videoconvert ! videoscale add-borders=true ! videorate \
             ! video/x-raw,format=I420,width=1280,height=720,framerate=30/1,pixel-aspect-ratio=1/1 ! tee name=out \
             out. ! {q} ! videoscale ! video/x-raw,width=640,height=360 ! {PREVIEW} \
             out. ! {q} ! pipewiresink mode=provide sync=false async=false \
             stream-properties=\"properties,media.class=Video/Source,media.type=Video,media.role=Camera,\
             media.category=Capture,node.name={node},node.description={label},node.virtual=true\""
        );
        if !test {
            // Only publish to a loopback explicitly configured for this application.
            if let Some(n) = loopback() {
                desc+=&format!(" out. ! {q} ! videoconvert ! video/x-raw,format=YUY2 ! v4l2sink device=/dev/video{n} sync=false async=false");
            }
        }
        let receiver = Self::new(&desc)?;
        if matches!(source, Source::LoopbackTest | Source::Moblin) {
            receiver
                .pipeline
                .by_name("wifi")
                .unwrap()
                .set_property("passphrase", key);
        }
        receiver.play()?;
        Ok(receiver)
    }
    pub fn frame(&self) -> Result<Option<Frame>> {
        while let Some(msg) = self.bus.pop() {
            match msg.view() {
                gst::MessageView::Error(e) => {
                    return Err(format!(
                        "{} · {}",
                        tr("Video processing failed", "视频处理失败"),
                        e.error()
                    )
                    .into())
                }
                gst::MessageView::Eos(_) => {
                    return Err(
                        tr("Video ended. Please reconnect.", "视频已结束，请重新连接").into(),
                    )
                }
                _ => {}
            }
        }
        self.preview
            .try_pull_sample(gst::ClockTime::from_mseconds(25))
            .map(|sample| Frame::read(&sample))
            .transpose()
    }
}
pub fn loopback() -> Option<u16> {
    let sys = std::fs::read_dir("/sys/devices/virtual/video4linux").ok()?;
    for entry in sys.flatten() {
        let path = entry.path();
        if std::fs::read_to_string(path.join("name")).is_ok_and(|s| s.trim() == "iPhone-Desk") {
            if let Some(n) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_prefix("video"))
                .and_then(|s| s.parse().ok())
            {
                return Some(n);
            }
        }
    }
    None
}

pub fn camera(ctx: &Context, ip: Ipv4Addr, key: &str, source: Source) -> Result<()> {
    let pattern = source == Source::TestPattern;
    let video = Video::camera(ip, key, source)?;
    let _server = if source == Source::Safari {
        let src = video
            .pipeline
            .by_name("browser")
            .unwrap()
            .downcast::<AppSrc>()
            .unwrap();
        Some(crate::safari::Server::start(ip, key, src)?)
    } else {
        None
    };
    ctx.status(if source == Source::Safari {
        tr(
            "Scan with your iPhone and tap Share camera.",
            "等待 Safari · 扫码后点「共享摄像头」",
        )
    } else if pattern {
        tr("Starting the test pattern…", "正在启动测试画面")
    } else {
        tr(
            "Waiting for Moblin. Tap Go Live on your iPhone.",
            "等待 Moblin 推流，请在手机上点 Go Live",
        )
    });
    let mut last = None;
    while !ctx.stopped() {
        if let Some(frame) = video.frame()? {
            if last.is_none() {
                ctx.status(if pattern {
                    tr(
                        "Testing. Select Desk-Test in your video app.",
                        "测试中 · 在视频应用中选择 Desk-Test",
                    )
                } else {
                    tr(
                        "Streaming. Select iPhone-Desk in your video app.",
                        "已接收 · 在视频应用中选择 iPhone-Desk",
                    )
                })
            }
            last = Some(Instant::now());
            ctx.present(frame);
        }
        if last.is_some_and(|t| t.elapsed() > Duration::from_secs(6)) {
            return Err(tr(
                "Video signal lost. Sharing stopped.",
                "视频信号中断，已停止共享",
            )
            .into());
        }
    }
    Ok(())
}

// Real H.264 transport test. Both the SRT sender and receiver are restricted to loopback.
pub fn self_test() -> Result<()> {
    let key = crate::config::secret()?;
    let video = Video::camera(Ipv4Addr::LOCALHOST, &key, Source::LoopbackTest)?;
    // Include an AAC audio track to exercise demuxing a stream like Moblin's.
    let tx = gst::parse::launch(&format!(
        "mpegtsmux name=mux alignment=7 ! srtsink name=tx uri=srt://127.0.0.1:{PORT} pbkeylen=16 sync=false \
         audiotestsrc wave=silence is-live=true ! avenc_aac ! aacparse ! queue ! mux. \
         videotestsrc pattern=ball is-live=true ! video/x-raw,width=640,height=360,framerate=30/1 \
         ! openh264enc ! h264parse ! queue ! mux."
    ))?.downcast::<gst::Pipeline>().unwrap();
    tx.by_name("tx").unwrap().set_property("passphrase", &key);
    tx.set_state(gst::State::Playing)?;
    let check = || -> Result<()> {
        let t = Instant::now();
        let mut count = 0;
        while t.elapsed() < Duration::from_secs(8) && count < 10 {
            if let Some(f) = video.frame()? {
                if f.width != 640 || f.height != 360 || !f.pixels.iter().any(|&v| v >= 200) {
                    return Err(tr("Unexpected preview frame.", "预览帧不正确").into());
                }
                count += 1;
            }
        }
        if count < 10 {
            return Err(tr("SRT timed out.", "SRT 超时").into());
        }
        println!("PASS · encrypted SRT → H.264 → 10 preview frames");
        let output = Command::new("timeout")
            .args([
                "6",
                "gst-launch-1.0",
                "-q",
                "pipewiresrc",
                "target-object=iphone-desk-test",
                "num-buffers=5",
                "!",
                "video/x-raw,format=I420,width=1280,height=720",
                "!",
                "fdsink",
                "fd=1",
            ])
            .output()?;
        if !output.status.success()
            || output.stdout.len() != 5 * 1280 * 720 * 3 / 2
            || !output.stdout.iter().any(|&v| v > 200)
        {
            return Err(format!(
                "{} · {} bytes · {}",
                tr("Failed to read PipeWire frames", "PipeWire 读帧失败"),
                output.stdout.len(),
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        println!("PASS · PipeWire → 5 frames at 1280×720");
        Ok(())
    };
    let res = check();
    let _ = tx.set_state(gst::State::Null);
    res
}
