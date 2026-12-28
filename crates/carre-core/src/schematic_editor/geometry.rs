//! 绘制模式节点的固定几何口径（前后端一致）。
//!
//! 画布按毫米绘制 A3 纸；一个符号节点是固定尺寸的矩形卡片，引脚均分在左右两侧。
//! 后端推导连接点并网时需要同一套引脚锚点公式，因此这里作为纯函数共享口径。

use super::model::{Point, SchematicNode, SchematicWire};

pub const NODE_WIDTH: f64 = 46.0;
pub const NODE_HEIGHT: f64 = 30.0;
pub const PIN_STEP: f64 = 5.0;
pub const GRID_STEP: f64 = 5.0;

/// 节点本地坐标（以节点中心为原点，未旋转 / 未镜像）的引脚锚点。
pub fn pin_anchor_local(node: &SchematicNode, pin_id: &str) -> Option<Point> {
    let pins = &node.pins;
    let index = pins.iter().position(|item| item == pin_id)?;
    let (left, right) = split_sides(pins.len());
    let (side_x, side_index, side_count) = if index < left {
        (-NODE_WIDTH / 2.0, index, left)
    } else {
        (NODE_WIDTH / 2.0, index - left, right)
    };
    let offset = if side_count <= 1 {
        0.0
    } else {
        (side_index as f64 - (side_count - 1) as f64 / 2.0) * PIN_STEP
    };
    Some(Point {
        x: side_x,
        y: offset,
    })
}

fn split_sides(total: usize) -> (usize, usize) {
    if total == 0 {
        return (0, 0);
    }
    let left = total.div_ceil(2);
    (left, total - left)
}

/// 节点本地 → 世界坐标：先镜像（翻转 x），再顺时针旋转，再平移到节点中心。
pub fn local_to_world(node: &SchematicNode, local: Point) -> Point {
    let x = if node.mirror { -local.x } else { local.x };
    let y = local.y;
    let rotated = match super::model::normalize_rotation(node.rotation) {
        90 => Point { x: -y, y: x },
        180 => Point { x: -x, y: -y },
        270 => Point { x: y, y: -x },
        _ => Point { x, y },
    };
    Point {
        x: node.x + rotated.x,
        y: node.y + rotated.y,
    }
}

pub fn pin_anchor(node: &SchematicNode, pin_id: &str) -> Option<Point> {
    let local = pin_anchor_local(node, pin_id)?;
    Some(local_to_world(node, local))
}

pub fn find_node<'a>(nodes: &'a [SchematicNode], id: &str) -> Option<&'a SchematicNode> {
    nodes.iter().find(|node| node.id == id)
}

/// 一条导线在世界坐标里的完整折线：引脚锚点 + 拐点 + 引脚锚点。
///
/// 空拐点时自动走中段竖线（start → 中间 x → end），保证默认就是正交折线。
pub fn wire_polyline(nodes: &[SchematicNode], wire: &SchematicWire) -> Option<Vec<Point>> {
    let from_node = find_node(nodes, &wire.from.node_id)?;
    let to_node = find_node(nodes, &wire.to.node_id)?;
    let start = pin_anchor(from_node, &wire.from.pin_id)?;
    let end = pin_anchor(to_node, &wire.to.pin_id)?;
    Some(orthogonal_path(start, &wire.points, end))
}

fn orthogonal_path(start: Point, waypoints: &[Point], end: Point) -> Vec<Point> {
    let mut out = vec![start];
    if waypoints.is_empty() {
        let mid_x = (start.x + end.x) / 2.0;
        out.push(Point { x: mid_x, y: start.y });
        out.push(Point { x: mid_x, y: end.y });
        out.push(end);
        dedupe_points(&mut out);
        return out;
    }
    let mut prev = start;
    for waypoint in waypoints {
        out.push(Point {
            x: waypoint.x,
            y: prev.y,
        });
        out.push(*waypoint);
        prev = *waypoint;
    }
    out.push(Point { x: end.x, y: prev.y });
    out.push(end);
    dedupe_points(&mut out);
    out
}

fn dedupe_points(points: &mut Vec<Point>) {
    points.dedup_by(|a, b| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6);
}

pub fn point_on_polyline(point: &Point, polyline: &[Point], tolerance: f64) -> bool {
    polyline
        .windows(2)
        .any(|pair| point_on_segment(point, &pair[0], &pair[1], tolerance))
}

fn point_on_segment(point: &Point, a: &Point, b: &Point, tolerance: f64) -> bool {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return (point.x - a.x).hypot(point.y - a.y) <= tolerance;
    }
    let t = ((point.x - a.x) * dx + (point.y - a.y) * dy) / len2;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let proj_x = a.x + t * dx;
    let proj_y = a.y + t * dy;
    (point.x - proj_x).hypot(point.y - proj_y) <= tolerance
}

/// 给导线补默认拐点（前端首次落线时可复用同一思路；该 helper 供测试/回写使用）。
pub fn snapped(value: f64) -> f64 {
    (value / GRID_STEP).round() * GRID_STEP
}