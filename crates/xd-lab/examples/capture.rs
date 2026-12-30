//! Render and read back the same pipeline as the Web lab, without a window.
use std::{error::Error, fs::File, io::BufWriter, time::Instant};
use xd_render::{MAX_SAMPLES, Renderer, Settings};
use xd_rhi::Gpu;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !matches!(args.len(), 0 | 4 | 5) || (args.len() == 5 && args[4] != "--bench") {
        return Err("usage: capture [out.png width height samples [--bench]]".into());
    }
    let number = |i: usize, default: u32| args.get(i).map_or(Ok(default), |s| s.parse::<u32>());
    let [width, height] = [number(1, 960)?, number(2, 600)?];
    let samples = number(3, 128)?;
    if !(1..=MAX_SAMPLES).contains(&samples) {
        return Err("expected 1..512 samples".into());
    }
    let path = args.first().map_or("studio.png", String::as_str);
    let gpu = pollster::block_on(Gpu::request(&wgpu::Instance::default(), None))?;
    println!("{} {:?}", gpu.adapter.get_info().name, gpu.capabilities());
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = Renderer::new(&gpu, [width, height], format)?;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Offscreen sRGB codes"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let scene = xd_scene::studio();
    let settings = Settings::default();
    if args.len() == 5 {
        let mut times = Vec::new();
        for i in 0..140 {
            let start = Instant::now();
            renderer.render(&gpu, &view, &scene, settings)?;
            gpu.device.poll(wgpu::PollType::Wait)?;
            if i >= 20 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{}x{} submit + wait, 20 warmup + 120 samples, ms: p50={:.3} p95={:.3} p99={:.3}",
            width, height, times[59], times[113], times[118]
        );
        renderer = Renderer::new(&gpu, [width, height], format)?;
    }
    let start = Instant::now();
    for _ in 0..samples {
        renderer.render(&gpu, &view, &scene, settings)?;
    }
    let bytes = read_rgba(&gpu, &target)?;
    let elapsed = start.elapsed();
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&bytes)?;
    writer.finish()?;
    println!("{path} {width}x{height} {samples} spp including readback in {elapsed:.2?}");
    Ok(())
}

fn read_rgba(gpu: &Gpu, texture: &wgpu::Texture) -> Result<Vec<u8>> {
    let bytes = xd_lab::offscreen::read_pixels(gpu, texture)?;
    if bytes.chunks_exact(4).all(|p| p == &bytes[..4]) {
        return Err("uniform image".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xd_render::View;

    /// This test must fail if the requested GPU is unavailable. No silent skip.
    #[test]
    #[ignore = "requires a real or software wgpu adapter"]
    fn studio_readback() -> Result<()> {
        let gpu = pollster::block_on(Gpu::request(&wgpu::Instance::default(), None))?;
        // Odd width exercises copy-row padding.
        let (width, height) = (301, 189);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer = Renderer::new(&gpu, [width, height], format)?;
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Regression"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut scene = xd_scene::studio();
        let mut settings = Settings::default();
        for i in 1..=16 {
            assert_eq!(renderer.render(&gpu, &view, &scene, settings)?, i);
        }
        let pixels = read_rgba(&gpu, &target)?;
        assert_eq!(pixels.len(), (width * height * 4) as usize);
        let pixel = |x: usize, y: usize| {
            let i = (y * width as usize + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        };
        let [r, g, b] = pixel(154, 73);
        assert!(
            r > 140 && r.saturating_sub(g.max(b)) > 50,
            "orange ball {r}/{g}/{b}"
        );
        let [r, g, b] = pixel(226, 130);
        assert!(g.min(b).saturating_sub(r) > 30, "teal ball {r}/{g}/{b}");
        settings.exposure += 1.;
        assert_eq!(renderer.render(&gpu, &view, &scene, settings)?, 17);
        settings.view = View::Albedo;
        assert_eq!(renderer.render(&gpu, &view, &scene, settings)?, 1);
        let colors = read_rgba(&gpu, &target)?;
        let i = (73 * width as usize + 154) * 4;
        // Linear base color (0.76, 0.062, 0.014) encoded to sRGB, no exposure.
        for (c, expected) in colors[i..i + 4].iter().zip([226, 70, 31, 255]) {
            assert!(
                c.abs_diff(expected) <= 2,
                "albedo = {:?}",
                &colors[i..i + 4]
            );
        }
        scene.spheres[0].center[1] += 0.2;
        assert_eq!(renderer.render(&gpu, &view, &scene, settings)?, 1);
        Ok(())
    }
}
