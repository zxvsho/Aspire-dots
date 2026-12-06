use super::oklab::{average, distance_squared};
use crate::color::{Oklab, Rgb};

const CLUSTER_COUNT: usize = 16;
const KMEANS_ITERATIONS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    KMeans,
    MedianCut,
    HueHistogram,
}

impl Algorithm {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "kmeans" => Some(Self::KMeans),
            "mediancut" => Some(Self::MedianCut),
            "hue" => Some(Self::HueHistogram),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::KMeans => "kmeans",
            Self::MedianCut => "mediancut",
            Self::HueHistogram => "hue",
        }
    }
}

pub(super) fn quantize(pixels: &[Rgb], algorithm: Algorithm, seed: u64) -> Vec<Rgb> {
    match algorithm {
        Algorithm::KMeans => kmeans(pixels, seed),
        Algorithm::MedianCut => median_cut(pixels),
        Algorithm::HueHistogram => hue_histogram(pixels),
    }
}

fn kmeans(pixels: &[Rgb], seed: u64) -> Vec<Rgb> {
    if pixels.is_empty() {
        return Vec::new();
    }

    let points: Vec<Oklab> = pixels.iter().map(|pixel| pixel.to_oklab()).collect();
    let count = points.len().min(CLUSTER_COUNT);
    let mut random = DeterministicRandom::new(seed);
    let first = random.index(points.len());
    let mut centers = vec![points[first]];

    while centers.len() < count {
        let distances: Vec<f32> = points
            .iter()
            .map(|point| {
                centers
                    .iter()
                    .map(|center| distance_squared(*point, *center))
                    .fold(f32::INFINITY, f32::min)
            })
            .collect();
        let total: f64 = distances.iter().map(|distance| f64::from(*distance)).sum();
        if total <= f64::EPSILON {
            centers.push(points[random.index(points.len())]);
            continue;
        }

        let mut threshold = random.unit() * total;
        let mut selected = points.len() - 1;
        for (index, distance) in distances.iter().enumerate() {
            threshold -= f64::from(*distance);
            if threshold <= 0.0 {
                selected = index;
                break;
            }
        }
        centers.push(points[selected]);
    }

    let mut labels = vec![usize::MAX; points.len()];
    for _ in 0..KMEANS_ITERATIONS {
        let mut changed = false;
        let mut sums = vec![[0.0_f64; 3]; centers.len()];
        let mut counts = vec![0_u64; centers.len()];
        for (index, point) in points.iter().enumerate() {
            let nearest = centers
                .iter()
                .enumerate()
                .min_by(|(_, left), (_, right)| {
                    distance_squared(*point, **left).total_cmp(&distance_squared(*point, **right))
                })
                .map(|(cluster, _)| cluster)
                .unwrap_or(0);
            changed |= labels[index] != nearest;
            labels[index] = nearest;
            sums[nearest][0] += f64::from(point.l);
            sums[nearest][1] += f64::from(point.a);
            sums[nearest][2] += f64::from(point.b);
            counts[nearest] += 1;
        }
        for (index, center) in centers.iter_mut().enumerate() {
            if counts[index] > 0 {
                let count = counts[index] as f64;
                *center = Oklab {
                    l: (sums[index][0] / count) as f32,
                    a: (sums[index][1] / count) as f32,
                    b: (sums[index][2] / count) as f32,
                };
            }
        }
        if !changed {
            break;
        }
    }

    unique_colors(centers.into_iter().map(Oklab::to_rgb).collect())
}

fn median_cut(pixels: &[Rgb]) -> Vec<Rgb> {
    if pixels.is_empty() {
        return Vec::new();
    }
    let mut buckets = vec![pixels.to_vec()];
    while buckets.len() < CLUSTER_COUNT {
        let Some((bucket_index, bucket)) = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.len() > 1)
            .max_by(|(_, left), (_, right)| {
                channel_range(left)
                    .total_cmp(&channel_range(right))
                    .then_with(|| left.len().cmp(&right.len()))
            })
        else {
            break;
        };
        let channel = widest_channel(bucket);
        let mut split = bucket.clone();
        split.sort_by(|left, right| {
            channel_value(*left, channel).total_cmp(&channel_value(*right, channel))
        });
        let right = split.split_off(split.len() / 2);
        buckets.remove(bucket_index);
        buckets.insert(bucket_index, right);
        buckets.insert(bucket_index, split);
    }
    unique_colors(buckets.iter().map(|bucket| average(bucket)).collect())
}

fn hue_histogram(pixels: &[Rgb]) -> Vec<Rgb> {
    let mut bins: Vec<Vec<Rgb>> = (0..24).map(|_| Vec::new()).collect();
    let mut neutral = Vec::new();
    for &pixel in pixels {
        let lch = pixel.to_oklch();
        if lch.c < 0.025 {
            neutral.push(pixel);
        } else {
            let index = ((lch.h / 15.0).floor() as usize).min(23);
            if let Some(bin) = bins.get_mut(index) {
                bin.push(pixel);
            }
        }
    }
    let mut colors: Vec<Rgb> = bins
        .iter()
        .filter(|bin| !bin.is_empty())
        .map(|bin| average(bin))
        .collect();
    if colors.is_empty() && !neutral.is_empty() {
        colors.push(average(&neutral));
    }
    unique_colors(colors)
}

fn widest_channel(bucket: &[Rgb]) -> usize {
    (0..3)
        .max_by(|left, right| {
            let range = |channel| {
                let (min, max) =
                    bucket
                        .iter()
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), color| {
                            let value = channel_value(*color, channel);
                            (min.min(value), max.max(value))
                        });
                max - min
            };
            range(*left).total_cmp(&range(*right))
        })
        .unwrap_or(0)
}

fn channel_range(bucket: &[Rgb]) -> f32 {
    (0..3)
        .map(|channel| {
            let (min, max) =
                bucket
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), color| {
                        let value = channel_value(*color, channel);
                        (min.min(value), max.max(value))
                    });
            max - min
        })
        .fold(0.0, f32::max)
}

fn channel_value(color: Rgb, channel: usize) -> f32 {
    let lab = color.to_oklab();
    match channel {
        0 => lab.l,
        1 => lab.a,
        _ => lab.b,
    }
}

fn unique_colors(colors: Vec<Rgb>) -> Vec<Rgb> {
    let mut unique = Vec::with_capacity(colors.len());
    for color in colors {
        if !unique.contains(&color) {
            unique.push(color);
        }
    }
    unique
}

struct DeterministicRandom(u64);

impl DeterministicRandom {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64) / ((1_u64 << 53) as f64)
    }

    fn index(&mut self, length: usize) -> usize {
        (self.next() % length as u64) as usize
    }
}
