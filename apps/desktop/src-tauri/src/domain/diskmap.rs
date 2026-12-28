use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::error::SweepError;

pub const DEFAULT_GROWTH_DELTA_MIN_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiskFileKind {
    Media,
    Model,
    Archive,
    DevBuild,
    Document,
    App,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskNode {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub is_lower_bound: bool,
    pub file_kind: DiskFileKind,
    pub item_count: u64,
    pub children: Vec<DiskNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskTypeStat {
    pub kind: DiskFileKind,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskGrowthDelta {
    pub path: String,
    pub name: String,
    pub previous_bytes: u64,
    pub current_bytes: u64,
    pub delta_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapScanRequest {
    pub generation_id: u64,
    pub root: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapScanStartResponse {
    pub generation_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapProgressPayload {
    pub generation_id: u64,
    pub current_path: String,
    pub estimated_bytes: u64,
    pub pending_dirs: usize,
    pub is_lower_bound: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapDonePayload {
    pub generation_id: u64,
    pub root: String,
    pub cancelled: bool,
    pub duration_ms: u64,
    pub total_bytes: u64,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub is_lower_bound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_node: Option<DiskNode>,
    pub type_stats: Vec<DiskTypeStat>,
    pub growth_deltas: Vec<DiskGrowthDelta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<SweepError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSnapshot {
    pub timestamp_ms: i64,
    pub root: String,
    pub dir_sizes: Vec<(String, u64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TreemapRect {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub is_lower_bound: bool,
    pub file_kind: DiskFileKind,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub is_other: bool,
    pub other_count: usize,
}

pub fn classify_file_kind(file_name: &str) -> DiskFileKind {
    let base = file_name
        .trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("");
    let Some((stem, ext)) = base.rsplit_once('.') else {
        return DiskFileKind::Other;
    };
    if stem.is_empty() || ext.is_empty() {
        return DiskFileKind::Other;
    }
    match ext.to_ascii_lowercase().as_str() {
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wav" | "flac" | "mp3" | "aac"
        | "png" | "jpg" | "jpeg" | "heic" | "heif" | "webp" | "tiff" | "tif" | "raw" | "dng"
        | "cr2" | "cr3" | "nef" | "arw" | "psd" | "ai" | "fig" | "sketch" => DiskFileKind::Media,
        "gguf" | "safetensors" | "pt" | "pth" | "ckpt" | "onnx" | "bin" | "mlmodel"
        | "mlpackage" | "tflite" | "pb" => DiskFileKind::Model,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "dmg" | "iso"
        | "img" | "pkg" | "msi" | "exe" | "appimage" | "deb" | "rpm" => DiskFileKind::Archive,
        "o" | "a" | "so" | "dylib" | "dll" | "lib" | "rlib" | "rmeta" | "class" | "jar"
        | "war" | "pyc" | "wasm" | "map" | "node" => DiskFileKind::DevBuild,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pages" | "numbers"
        | "key" | "md" | "txt" | "csv" | "rtf" | "epub" => DiskFileKind::Document,
        "app" => DiskFileKind::App,
        _ => DiskFileKind::Other,
    }
}

fn path_leaf_name(path: &str) -> String {
    path.split(['/', '\\'])
        .rfind(|seg| !seg.is_empty())
        .unwrap_or(path)
        .to_string()
}

pub fn compute_growth_deltas(
    prev: &DiskSnapshot,
    curr: &DiskSnapshot,
    min_delta_bytes: u64,
) -> Vec<DiskGrowthDelta> {
    if prev.root != curr.root || prev.dir_sizes.is_empty() {
        return Vec::new();
    }
    let prev_map: HashMap<&str, u64> = prev
        .dir_sizes
        .iter()
        .map(|(p, size)| (p.as_str(), *size))
        .collect();
    let mut deltas = Vec::new();
    for (path, curr_bytes) in &curr.dir_sizes {
        let prev_bytes = prev_map.get(path.as_str()).copied().unwrap_or(0);
        let delta = curr_bytes.saturating_sub(prev_bytes);
        if delta >= min_delta_bytes {
            deltas.push(DiskGrowthDelta {
                path: path.clone(),
                name: path_leaf_name(path),
                previous_bytes: prev_bytes,
                current_bytes: *curr_bytes,
                delta_bytes: delta,
            });
        }
    }
    deltas.sort_by(|a, b| {
        b.delta_bytes
            .cmp(&a.delta_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });
    deltas
}

struct TreemapItem {
    id: String,
    name: String,
    path: String,
    is_dir: bool,
    size_bytes: u64,
    is_lower_bound: bool,
    file_kind: DiskFileKind,
    is_other: bool,
    other_count: usize,
    area: f64,
}

fn worst_aspect_ratio(row_min: f64, row_max: f64, row_sum: f64, side: f64) -> f64 {
    if side <= 0.0 || row_sum <= 0.0 || row_min <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = row_sum * row_sum;
    let w2 = side * side;
    let a = (w2 * row_max) / s2;
    let b = s2 / (w2 * row_min);
    a.max(b)
}

pub fn layout_squarified_treemap(
    nodes: &[DiskNode],
    width: f64,
    height: f64,
    max_items: usize,
) -> Vec<TreemapRect> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }

    let mut filtered: Vec<&DiskNode> = nodes.iter().filter(|n| n.size_bytes > 0).collect();
    if filtered.is_empty() {
        return Vec::new();
    }
    filtered.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });

    let mut items: Vec<TreemapItem> = if max_items >= 1 && filtered.len() > max_items {
        let keep = max_items - 1;
        let mut out: Vec<TreemapItem> = filtered[..keep]
            .iter()
            .map(|n| TreemapItem {
                id: n.id.clone(),
                name: n.name.clone(),
                path: n.path.clone(),
                is_dir: n.is_dir,
                size_bytes: n.size_bytes,
                is_lower_bound: n.is_lower_bound,
                file_kind: n.file_kind,
                is_other: false,
                other_count: 0,
                area: 0.0,
            })
            .collect();
        let tail = &filtered[keep..];
        let tail_sum = tail
            .iter()
            .fold(0u64, |acc, n| acc.saturating_add(n.size_bytes));
        let tail_lower_bound = tail.iter().any(|n| n.is_lower_bound);
        out.push(TreemapItem {
            id: "__other__".to_string(),
            name: "Other".to_string(),
            path: "__other__".to_string(),
            is_dir: false,
            size_bytes: tail_sum,
            is_lower_bound: tail_lower_bound,
            file_kind: DiskFileKind::Other,
            is_other: true,
            other_count: tail.len(),
            area: 0.0,
        });
        out.sort_by(|a, b| {
            b.size_bytes
                .cmp(&a.size_bytes)
                .then_with(|| a.path.cmp(&b.path))
        });
        out
    } else {
        filtered
            .into_iter()
            .map(|n| TreemapItem {
                id: n.id.clone(),
                name: n.name.clone(),
                path: n.path.clone(),
                is_dir: n.is_dir,
                size_bytes: n.size_bytes,
                is_lower_bound: n.is_lower_bound,
                file_kind: n.file_kind,
                is_other: false,
                other_count: 0,
                area: 0.0,
            })
            .collect()
    };

    let total_bytes: u128 = items.iter().map(|i| i.size_bytes as u128).sum();
    if total_bytes == 0 {
        return Vec::new();
    }
    let total_area = width * height;
    if !total_area.is_finite() {
        return Vec::new();
    }
    let total_bytes_f = total_bytes as f64;
    for item in &mut items {
        item.area = (item.size_bytes as f64 / total_bytes_f) * total_area;
    }

    let mut rects = Vec::with_capacity(items.len());
    let mut rx = 0.0_f64;
    let mut ry = 0.0_f64;
    let mut rw = width;
    let mut rh = height;
    let mut idx = 0usize;

    while idx < items.len() {
        let vertical_strip = rw >= rh;
        let short_side = if vertical_strip { rh } else { rw };

        let row_start = idx;
        let first_area = items[idx].area;
        let mut row_sum = first_area;
        let mut row_min = first_area;
        let mut row_max = first_area;
        idx += 1;

        while idx < items.len() && short_side > 0.0 {
            let next_area = items[idx].area;
            let cur_worst = worst_aspect_ratio(row_min, row_max, row_sum, short_side);
            let next_sum = row_sum + next_area;
            let next_min = row_min.min(next_area);
            let next_max = row_max.max(next_area);
            let next_worst = worst_aspect_ratio(next_min, next_max, next_sum, short_side);
            if next_worst <= cur_worst {
                row_sum = next_sum;
                row_min = next_min;
                row_max = next_max;
                idx += 1;
            } else {
                break;
            }
        }

        let row = &items[row_start..idx];
        let is_last_row = idx == items.len();

        if vertical_strip {
            let strip_w = if is_last_row {
                rw
            } else if rh > 0.0 {
                (row_sum / rh).clamp(0.0, rw)
            } else {
                0.0
            };
            let mut cy = ry;
            let max_y = ry + rh;
            for (k, item) in row.iter().enumerate() {
                let rem_h = (max_y - cy).max(0.0);
                let item_h = if k + 1 == row.len() {
                    rem_h
                } else if row_sum > 0.0 {
                    ((item.area / row_sum) * rh).clamp(0.0, rem_h)
                } else {
                    0.0
                };
                rects.push(TreemapRect {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    path: item.path.clone(),
                    is_dir: item.is_dir,
                    size_bytes: item.size_bytes,
                    is_lower_bound: item.is_lower_bound,
                    file_kind: item.file_kind,
                    x: rx,
                    y: cy,
                    w: strip_w,
                    h: item_h,
                    is_other: item.is_other,
                    other_count: item.other_count,
                });
                cy += item_h;
            }
            rx = (rx + strip_w).min(width);
            rw = (width - rx).max(0.0);
        } else {
            let strip_h = if is_last_row {
                rh
            } else if rw > 0.0 {
                (row_sum / rw).clamp(0.0, rh)
            } else {
                0.0
            };
            let mut cx = rx;
            let max_x = rx + rw;
            for (k, item) in row.iter().enumerate() {
                let rem_w = (max_x - cx).max(0.0);
                let item_w = if k + 1 == row.len() {
                    rem_w
                } else if row_sum > 0.0 {
                    ((item.area / row_sum) * rw).clamp(0.0, rem_w)
                } else {
                    0.0
                };
                rects.push(TreemapRect {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    path: item.path.clone(),
                    is_dir: item.is_dir,
                    size_bytes: item.size_bytes,
                    is_lower_bound: item.is_lower_bound,
                    file_kind: item.file_kind,
                    x: cx,
                    y: ry,
                    w: item_w,
                    h: strip_h,
                    is_other: item.is_other,
                    other_count: item.other_count,
                });
                cx += item_w;
            }
            ry = (ry + strip_h).min(height);
            rh = (height - ry).max(0.0);
        }
    }

    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_file_kind_serializes_camelcase() {
        assert_eq!(
            serde_json::to_string(&DiskFileKind::DevBuild).unwrap(),
            "\"devBuild\""
        );
        assert_eq!(
            serde_json::from_str::<DiskFileKind>("\"model\"").unwrap(),
            DiskFileKind::Model
        );
    }

    #[test]
    fn diskmap_payloads_roundtrip_and_omit_none_fields() {
        let req = DiskMapScanRequest {
            generation_id: 7,
            root: "/Users/test".into(),
        };
        let req_val = serde_json::to_value(&req).unwrap();
        assert_eq!(req_val["generationId"], 7);
        assert_eq!(serde_json::from_value::<DiskMapScanRequest>(req_val).unwrap(), req);

        let start = DiskMapScanStartResponse { generation_id: 7 };
        assert_eq!(
            serde_json::to_value(&start).unwrap()["generationId"],
            7
        );

        let prog = DiskMapProgressPayload {
            generation_id: 7,
            current_path: "/Users/test/Downloads".into(),
            estimated_bytes: 1024,
            pending_dirs: 3,
            is_lower_bound: true,
        };
        let prog_val = serde_json::to_value(&prog).unwrap();
        assert_eq!(prog_val["pendingDirs"], 3);
        assert_eq!(
            serde_json::from_value::<DiskMapProgressPayload>(prog_val).unwrap(),
            prog
        );

        let done = DiskMapDonePayload {
            generation_id: 7,
            root: "/Users/test".into(),
            cancelled: false,
            duration_ms: 420,
            total_bytes: 4096,
            disk_used_bytes: 100_000,
            disk_total_bytes: 200_000,
            is_lower_bound: false,
            root_node: Some(DiskNode {
                id: "n-1".into(),
                name: "test".into(),
                path: "/Users/test".into(),
                is_dir: true,
                size_bytes: 4096,
                is_lower_bound: false,
                file_kind: DiskFileKind::Other,
                item_count: 1,
                children: Vec::new(),
            }),
            type_stats: vec![DiskTypeStat {
                kind: DiskFileKind::DevBuild,
                bytes: 2048,
                count: 5,
            }],
            growth_deltas: vec![DiskGrowthDelta {
                path: "/Users/test/target".into(),
                name: "target".into(),
                previous_bytes: 1024,
                current_bytes: 2048,
                delta_bytes: 1024,
            }],
            error: None,
        };
        let done_val = serde_json::to_value(&done).unwrap();
        assert!(done_val.get("error").is_none());
        assert_eq!(done_val["rootNode"]["fileKind"], "other");
        assert_eq!(done_val["typeStats"][0]["kind"], "devBuild");
        assert_eq!(done_val["growthDeltas"][0]["deltaBytes"], 1024);
        assert_eq!(
            serde_json::from_value::<DiskMapDonePayload>(done_val).unwrap(),
            done
        );
    }

    fn make_node(id: &str, path: &str, size_bytes: u64) -> DiskNode {
        DiskNode {
            id: id.into(),
            name: id.into(),
            path: path.into(),
            is_dir: false,
            size_bytes,
            is_lower_bound: false,
            file_kind: DiskFileKind::Other,
            item_count: 1,
            children: Vec::new(),
        }
    }

    #[test]
    fn classify_file_kind_covers_all_categories_and_dotfiles() {
        assert_eq!(classify_file_kind("movie.MP4"), DiskFileKind::Media);
        assert_eq!(classify_file_kind("photo.dng"), DiskFileKind::Media);
        assert_eq!(classify_file_kind("mock.fig"), DiskFileKind::Media);
        assert_eq!(classify_file_kind("model.gguf"), DiskFileKind::Model);
        assert_eq!(classify_file_kind("weights.safetensors"), DiskFileKind::Model);
        assert_eq!(classify_file_kind("backup.tar.zst"), DiskFileKind::Archive);
        assert_eq!(classify_file_kind("installer.dmg"), DiskFileKind::Archive);
        assert_eq!(classify_file_kind("libfoo.dylib"), DiskFileKind::DevBuild);
        assert_eq!(classify_file_kind("module.wasm"), DiskFileKind::DevBuild);
        assert_eq!(classify_file_kind("spec.pdf"), DiskFileKind::Document);
        assert_eq!(classify_file_kind("notes.md"), DiskFileKind::Document);
        assert_eq!(classify_file_kind("Sweep.app"), DiskFileKind::App);
        assert_eq!(classify_file_kind("Sweep.app/"), DiskFileKind::App);
        assert_eq!(classify_file_kind("C:\\Apps\\Sweep.app\\"), DiskFileKind::App);
        assert_eq!(classify_file_kind("dir/clip.mp4///"), DiskFileKind::Media);
        assert_eq!(classify_file_kind(".gitignore"), DiskFileKind::Other);
        assert_eq!(classify_file_kind(".hidden.png"), DiskFileKind::Media);
        assert_eq!(classify_file_kind("README"), DiskFileKind::Other);
        assert_eq!(classify_file_kind("file."), DiskFileKind::Other);
        assert_eq!(classify_file_kind("archive.unknown"), DiskFileKind::Other);
    }

    #[test]
    fn compute_growth_deltas_respects_threshold_root_and_sort_order() {
        assert_eq!(DEFAULT_GROWTH_DELTA_MIN_BYTES, 1024 * 1024 * 1024);

        let gib = DEFAULT_GROWTH_DELTA_MIN_BYTES;
        let prev = DiskSnapshot {
            timestamp_ms: 1000,
            root: "/Users/alice".into(),
            dir_sizes: vec![
                ("/Users/alice/a".into(), gib),
                ("/Users/alice/b".into(), 500),
                ("/Users/alice/c".into(), 2 * gib),
            ],
        };
        let curr = DiskSnapshot {
            timestamp_ms: 2000,
            root: "/Users/alice".into(),
            dir_sizes: vec![
                ("/Users/alice/a".into(), 2 * gib),          // +1 GiB (included)
                ("/Users/alice/b".into(), gib - 1),          // < 1 GiB (excluded)
                ("/Users/alice/c".into(), 5 * gib),          // +3 GiB (included)
                ("/Users/alice/newdir/".into(), 2 * gib),    // new dir +2 GiB (included)
                ("/Users/alice/d".into(), 3 * gib),          // +3 GiB (tie with c, sorts after)
                ("/Users/alice/e".into(), 4 * gib),          // +4 GiB (largest)
            ],
        };
        let mut curr_tie = curr.clone();
        curr_tie.dir_sizes.push(("/Users/alice/tie_b".into(), 2 * gib));
        curr_tie.dir_sizes.push(("/Users/alice/tie_a".into(), 2 * gib));

        let deltas = compute_growth_deltas(&prev, &curr_tie, gib);
        let paths: Vec<&str> = deltas.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "/Users/alice/e",
                "/Users/alice/c",
                "/Users/alice/d",
                "/Users/alice/newdir/",
                "/Users/alice/tie_a",
                "/Users/alice/tie_b",
                "/Users/alice/a",
            ]
        );
        assert_eq!(deltas[3].name, "newdir");
        assert_eq!(deltas[3].previous_bytes, 0);
        assert_eq!(deltas[3].current_bytes, 2 * gib);
        assert_eq!(deltas[3].delta_bytes, 2 * gib);

        // Snapshot serialization roundtrip
        let snap_val = serde_json::to_value(&prev).unwrap();
        assert_eq!(snap_val["timestampMs"], 1000);
        assert_eq!(snap_val["dirSizes"][0][0], "/Users/alice/a");
        assert_eq!(
            serde_json::from_value::<DiskSnapshot>(snap_val).unwrap(),
            prev
        );

        // Different root is skipped
        let other_root = DiskSnapshot {
            root: "/Users/bob".into(),
            ..curr_tie.clone()
        };
        assert!(compute_growth_deltas(&prev, &other_root, gib).is_empty());

        // Empty previous snapshot is skipped (brand-new scan)
        let empty_prev = DiskSnapshot {
            timestamp_ms: 0,
            root: "/Users/alice".into(),
            dir_sizes: Vec::new(),
        };
        assert!(compute_growth_deltas(&empty_prev, &curr_tie, gib).is_empty());
    }

    fn assert_valid_treemap_invariants(rects: &[TreemapRect], width: f64, height: f64) {
        let eps = 1e-6;
        let mut area_sum = 0.0;
        for r in rects {
            assert!(r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite());
            assert!(r.w >= 0.0 && r.h >= 0.0, "negative size: {r:?}");
            assert!(r.x >= -eps && r.y >= -eps, "out of origin bounds: {r:?}");
            assert!(
                r.x + r.w <= width + eps && r.y + r.h <= height + eps,
                "out of max bounds: {r:?} for ({width}, {height})"
            );
            area_sum += r.w * r.h;
        }
        assert!(
            (area_sum - width * height).abs() <= 1e-3,
            "area mismatch: got {area_sum}, expected {}",
            width * height
        );
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let a = &rects[i];
                let b = &rects[j];
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                let overlap = ox.max(0.0) * oy.max(0.0);
                assert!(overlap <= eps, "rects overlap ({overlap}): {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn layout_squarified_treemap_handles_empty_zero_single_and_invariants() {
        assert!(layout_squarified_treemap(&[], 800.0, 600.0, 20).is_empty());
        assert!(layout_squarified_treemap(&[make_node("a", "/a", 0)], 800.0, 600.0, 20).is_empty());
        assert!(layout_squarified_treemap(&[make_node("a", "/a", 10)], 0.0, 600.0, 20).is_empty());
        assert!(layout_squarified_treemap(&[make_node("a", "/a", 10)], 800.0, -5.0, 20).is_empty());
        assert!(layout_squarified_treemap(&[make_node("a", "/a", 10)], f64::MAX, 2.0, 20).is_empty());

        let single = layout_squarified_treemap(&[make_node("a", "/a", 100)], 640.0, 480.0, 20);
        assert_eq!(single.len(), 1);
        assert_valid_treemap_invariants(&single, 640.0, 480.0);
        assert!(!single[0].is_other);
        assert_eq!(single[0].other_count, 0);

        let nodes = vec![
            make_node("n1", "/n1", 600),
            make_node("n2", "/n2", 600),
            make_node("n3", "/n3", 400),
            make_node("n4", "/n4", 300),
            make_node("n5", "/n5", 200),
            make_node("n6", "/n6", 200),
            make_node("n7", "/n7", 100),
            make_node("zero", "/zero", 0),
        ];
        let rects = layout_squarified_treemap(&nodes, 1000.0, 600.0, 10);
        assert_eq!(rects.len(), 7);
        assert_valid_treemap_invariants(&rects, 1000.0, 600.0);

        // Tail aggregation when exceeding max_items
        let capped = layout_squarified_treemap(&nodes, 1000.0, 600.0, 4);
        assert_eq!(capped.len(), 4);
        let other = capped.iter().find(|r| r.is_other).expect("other rect");
        assert_eq!(other.id, "__other__");
        assert_eq!(other.other_count, 4);
        assert_eq!(other.size_bytes, 300 + 200 + 200 + 100);
        assert_valid_treemap_invariants(&capped, 1000.0, 600.0);
    }
}
