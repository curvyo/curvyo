//! Runs a list of pixel steps on a working image (ADR 0073 §3, §7, §9), at once or a band of rows
//! at a time between the host's ticks (`specs/0135` criterion 13): the adjusted image.

use crate::adjust_laser_grey::LaserGreyRun;
use crate::adjust_plane::{GreyPlane, luminance, over_white};
use crate::adjust_result::{
    StoredPixels, denoised, mapped_mask, masked, opaque_over_white, replaced,
};
use crate::adjust_step::{PixelStep, StepRun};
use crate::adjust_tone::channel_mix_grey;
use crate::working::WorkingImage;

/// The adjusted image of a working image (ADR 0073 §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adjusted {
    /// No step: the working image itself (the `0123` input, byte for byte).
    Unchanged,
    /// Colour steps only: opaque RGBA, alpha composited over white.
    Rgba(WorkingImage),
    /// After the first grey step.
    Grey(GreyPlane),
}

/// `steps` run in order on `image`. Steps that run per channel (Denoise) before the first grey
/// step run on red, green and blue composited over white; the first other step turns the
/// picture grey with the luminance of `over_white_grey` (so a lone neutral step reproduces the
/// `0123` grey), and every step from there runs on the grey. An empty list is
/// [`Adjusted::Unchanged`].
#[must_use]
pub fn run_steps(image: &WorkingImage, steps: &[PixelStep]) -> Adjusted {
    AdjustRun::new(image, steps).finish()
}

/// [`run_steps`] reading the stored results of the AI steps from `results`; a step whose result
/// is not held changes nothing.
#[must_use]
pub fn run_steps_with(
    image: &WorkingImage,
    steps: &[PixelStep],
    results: &StoredPixels,
) -> Adjusted {
    AdjustRun::with_results(image, steps, u64::MAX, results).finish()
}

/// The picture an AI step reads (ADR 0077 §2): `image` after the steps before it (`upstream`,
/// the geometry band) as opaque RGBA composited over white, at full resolution.
#[must_use]
pub fn step_input(
    image: &WorkingImage,
    upstream: &[PixelStep],
    results: &StoredPixels,
) -> WorkingImage {
    match run_steps_with(image, upstream, results) {
        Adjusted::Unchanged => opaque_over_white(image),
        Adjusted::Rgba(rgba) => rgba,
        Adjusted::Grey(plane) => WorkingImage {
            width: plane.width,
            height: plane.height,
            pixels: plane.grey.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            original_size: image.original_size,
            truncated: image.truncated,
            animated: image.animated,
        },
    }
}

/// The work units of one pixel turned from three channels to grey.
const CONVERT_WORK: u64 = 2;

/// The planes an adjustment is worked on.
#[derive(Debug, Clone)]
enum Planes {
    Unchanged,
    Channels(Box<[GreyPlane; 3]>),
    Grey(GreyPlane),
}

/// [`run_steps`] worked a band of rows at a time (`specs/0135` criterion 13, ADR 0073 §8): each
/// [`AdjustRun::advance`] works about the units it is given (one unit per pixel of a box pass,
/// 24 per denoised pixel) and at least one row, so no tick of the host runs a whole adjustment;
/// the result is the bytes of [`run_steps`].
#[derive(Debug, Clone)]
pub struct AdjustRun {
    steps: Vec<PixelStep>,
    /// The first step that runs on the grey.
    first_grey: Option<usize>,
    planes: Planes,
    /// The step being worked and, before the first grey step, its channel.
    next: usize,
    channel: usize,
    running: Option<StepRun>,
    /// The metadata of the input, for a colour result.
    meta: ((u32, u32), bool, bool),
    /// The first step that did not fit the memory budget, and every one after it, not run.
    not_run: Option<usize>,
    /// The stored results the AI steps read.
    results: StoredPixels,
    /// Laser grey being worked from the three channels (it reads all three and writes the grey).
    laser: Option<Box<LaserGreyRun>>,
}

/// The bytes a run holds while step `index` of `steps` is worked on a picture of `pixels`
/// pixels (ADR 0073 §9, `specs/0135` criterion 56): the RGBA source the caller keeps, the planes
/// (three channels before the first grey step, one grey after it; both while turning grey) and
/// the copy the step starts from.
#[must_use]
pub fn step_bytes(pixels: u64, steps: &[PixelStep], index: usize) -> u64 {
    let planes = match steps.iter().position(|s| !s.per_channel()) {
        // The three channels and the grey made from them (at index 0 only a step that builds the
        // grey itself holds the channels; another one reads the grey straight from the source).
        Some(grey) if grey == index && (index > 0 || steps[index].builds_grey()) => {
            return 8 * pixels;
        }
        Some(grey) if index >= grey => 1,
        _ => 3,
    };
    4 * pixels + (planes + 1) * pixels
}

/// The most bytes [`step_bytes`] reaches over `steps`: about 2 x the working image for a colour
/// chain, 1.5 x once grey.
#[must_use]
pub fn peak_bytes(pixels: u64, steps: &[PixelStep]) -> u64 {
    (0..steps.len())
        .map(|i| step_bytes(pixels, steps, i))
        .max()
        .unwrap_or(0)
}

impl AdjustRun {
    /// The run of `steps` on `image`; the picture is read (composited over white, turned grey
    /// for a first grey step) now.
    #[must_use]
    pub fn new(image: &WorkingImage, steps: &[PixelStep]) -> Self {
        Self::within(image, steps, u64::MAX)
    }

    /// [`Self::new`] holding at most `budget` bytes (criterion 56): the first step whose
    /// [`step_bytes`] exceed it and every step after it are not run, and the picture is what the
    /// steps before it made.
    #[must_use]
    pub fn within(image: &WorkingImage, steps: &[PixelStep], budget: u64) -> Self {
        Self::with_results(image, steps, budget, &StoredPixels::default())
    }

    /// [`Self::within`] reading the AI steps' stored results from `results` (only the ones
    /// `steps` name are kept).
    #[must_use]
    pub fn with_results(
        image: &WorkingImage,
        steps: &[PixelStep],
        budget: u64,
        results: &StoredPixels,
    ) -> Self {
        let mut kept = StoredPixels::default();
        for hash in steps.iter().filter_map(|s| s.result()) {
            if let Some(pixels) = results.get(&hash) {
                kept.insert(hash, std::sync::Arc::clone(pixels));
            }
        }
        let pixels = u64::from(image.width.max(1)) * u64::from(image.height.max(1));
        let fits = (0..steps.len()).find(|&i| step_bytes(pixels, steps, i) > budget);
        let steps = &steps[..fits.unwrap_or(steps.len())];
        let first_grey = steps.iter().position(|s| !s.per_channel());
        let planes = if steps.is_empty() {
            Planes::Unchanged
        } else if first_grey == Some(0) && !steps[0].builds_grey() {
            Planes::Grey(GreyPlane::of_rgba(image))
        } else {
            Planes::Channels(Box::new(channels(image)))
        };
        Self {
            steps: steps.to_vec(),
            first_grey,
            planes,
            next: 0,
            channel: 0,
            running: None,
            meta: (image.original_size, image.truncated, image.animated),
            not_run: fits,
            results: kept,
            laser: None,
        }
    }

    /// The index of the first step that did not fit the budget (it and the steps after it are
    /// not run); `None` when every step runs.
    #[must_use]
    pub const fn not_run(&self) -> Option<usize> {
        self.not_run
    }

    /// Whether every step has run.
    #[must_use]
    pub const fn done(&self) -> bool {
        self.next >= self.steps.len()
    }

    /// Works about `work` units, at least one row; whether every step has run.
    pub fn advance(&mut self, work: u64) -> bool {
        let mut work = work;
        while !self.done() {
            if Some(self.next) == self.first_grey
                && let Planes::Channels(channels) = &self.planes
            {
                if matches!(self.steps[self.next], PixelStep::LaserGrey { .. }) {
                    if !self.laser_grey(&mut work) {
                        return false;
                    }
                    self.next += 1;
                    if work == 0 {
                        break;
                    }
                    continue;
                }
                work = work.saturating_sub(CONVERT_WORK * channels[0].pixels());
                self.planes = Planes::Grey(match self.steps[self.next] {
                    PixelStep::ChannelMix { weights } => mixed_grey(channels, weights),
                    _ => grey_of(channels),
                });
            }
            let step = self.steps[self.next];
            if step.result().is_some() {
                work = work.saturating_sub(self.apply_result(step));
                self.channel = 0;
                self.next += 1;
                if work == 0 {
                    break;
                }
                continue;
            }
            let plane = match &mut self.planes {
                Planes::Unchanged => return true,
                Planes::Channels(channels) => &mut channels[self.channel],
                Planes::Grey(grey) => grey,
            };
            let run = self.running.get_or_insert_with(|| {
                // The start copies the plane.
                work = work.saturating_sub(plane.pixels());
                step.start(plane)
            });
            if !run.work(plane, &mut work) {
                return false;
            }
            self.running = None;
            if matches!(self.planes, Planes::Channels(_)) && self.channel < 2 {
                self.channel += 1;
            } else {
                self.channel = 0;
                self.next += 1;
            }
            if work == 0 {
                break;
            }
        }
        self.done()
    }

    /// Works the Laser grey step at `self.next` from the three channels (`specs/cb8k` `adrs.md`
    /// L2): its base grey is made at the start, then rows; whether it is done, the planes then
    /// the grey.
    fn laser_grey(&mut self, work: &mut u64) -> bool {
        let (
            Planes::Channels(channels),
            PixelStep::LaserGrey {
                radius,
                contrast_pct,
                base,
            },
        ) = (&self.planes, self.steps[self.next])
        else {
            return true;
        };
        let run = self.laser.get_or_insert_with(|| {
            *work = work.saturating_sub(CONVERT_WORK * channels[0].pixels());
            let grey = base.map_or_else(
                || grey_of(channels),
                |weights| mixed_grey(channels, weights),
            );
            Box::new(LaserGreyRun::new(
                channels,
                grey,
                radius.round_px(),
                contrast_pct,
            ))
        });
        if !run.work(channels, work) {
            return false;
        }
        if let Some(done) = self.laser.take() {
            self.planes = Planes::Grey(done.finish());
        }
        true
    }

    /// Applies the stored result of `step` to every plane at once (ADR 0077 §3); the work done.
    /// A result that is not held changes nothing.
    fn apply_result(&mut self, step: PixelStep) -> u64 {
        let Some(hash) = step.result() else {
            return 0;
        };
        let Some(stored) = self.results.get(&hash).cloned() else {
            return 0;
        };
        let planes: Vec<&mut GreyPlane> = match &mut self.planes {
            Planes::Unchanged => return 0,
            Planes::Channels(channels) => channels.iter_mut().collect(),
            Planes::Grey(grey) => vec![grey],
        };
        let channels = planes.len();
        let size = (planes[0].width, planes[0].height);
        let pixels = planes[0].pixels() * channels as u64;
        match step {
            PixelStep::Upscale { .. } => {
                for (plane, new) in planes.into_iter().zip(replaced(&stored, channels)) {
                    *plane = new;
                }
            }
            PixelStep::AiDenoise { strength_pct, .. } => {
                for (c, plane) in planes.into_iter().enumerate() {
                    denoised(plane, &stored, (channels == 3).then_some(c), strength_pct);
                }
            }
            PixelStep::Mask {
                threshold_pct,
                softness_pct,
                ..
            } => {
                let mask = mapped_mask(&stored, size, threshold_pct, softness_pct);
                for plane in planes {
                    masked(plane, &mask);
                }
            }
            _ => {}
        }
        pixels
    }

    /// The adjusted image, the steps not run yet run now.
    #[must_use]
    pub fn finish(mut self) -> Adjusted {
        self.advance(u64::MAX);
        let (original_size, truncated, animated) = self.meta;
        match self.planes {
            Planes::Unchanged => Adjusted::Unchanged,
            Planes::Channels(channels) => {
                Adjusted::Rgba(rgba((original_size, truncated, animated), &channels))
            }
            Planes::Grey(grey) => Adjusted::Grey(grey),
        }
    }
}

/// Red, green and blue of `image` composited over white, one plane each.
fn channels(image: &WorkingImage) -> [GreyPlane; 3] {
    let (width, height) = (image.width.max(1), image.height.max(1));
    let n = width as usize * height as usize;
    if image.pixels.len() != n * 4 {
        return [
            GreyPlane::white(1, 1),
            GreyPlane::white(1, 1),
            GreyPlane::white(1, 1),
        ];
    }
    let mut planes = [vec![0; n], vec![0; n], vec![0; n]];
    for (i, p) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
        for (c, plane) in planes.iter_mut().enumerate() {
            plane[i] = over_white(p[c], p[3]);
        }
    }
    planes.map(|grey| GreyPlane {
        width,
        height,
        grey,
    })
}

/// The luminance grey of three channel planes.
fn grey_of(channels: &[GreyPlane; 3]) -> GreyPlane {
    let [r, g, b] = channels;
    GreyPlane {
        width: r.width,
        height: r.height,
        grey: r
            .grey
            .iter()
            .zip(&g.grey)
            .zip(&b.grey)
            .map(|((&r, &g), &b)| luminance(r, g, b))
            .collect(),
    }
}

/// The grey of three channel planes by Channel mix `weights` (criterion 6): a picture whose
/// every pixel is neutral keeps its grey.
fn mixed_grey(channels: &[GreyPlane; 3], weights: [i16; 3]) -> GreyPlane {
    let [r, g, b] = channels;
    let neutral = r.grey == g.grey && g.grey == b.grey;
    GreyPlane {
        width: r.width,
        height: r.height,
        grey: if neutral {
            r.grey.clone()
        } else {
            r.grey
                .iter()
                .zip(&g.grey)
                .zip(&b.grey)
                .map(|((&r, &g), &b)| channel_mix_grey(r, g, b, weights))
                .collect()
        },
    }
}

/// An opaque working image of three channel planes, with the input's original size, truncated
/// and animated marks.
fn rgba(
    (original_size, truncated, animated): ((u32, u32), bool, bool),
    channels: &[GreyPlane; 3],
) -> WorkingImage {
    let [r, g, b] = channels;
    let pixels = r
        .grey
        .iter()
        .zip(&g.grey)
        .zip(&b.grey)
        .flat_map(|((&r, &g), &b)| [r, g, b, 255])
        .collect();
    WorkingImage {
        width: r.width,
        height: r.height,
        pixels,
        original_size,
        truncated,
        animated,
    }
}

#[cfg(test)]
#[path = "adjust_run_tests.rs"]
mod tests;
