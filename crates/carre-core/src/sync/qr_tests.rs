//! 局域网同步二维码编码单测：矩阵是合法方阵、三个角带标准定位图形、空内容报错。 */
use super::*;

fn is_finder(matrix: &[Vec<bool>], ox: usize, oy: usize) -> bool {
    for dy in 0..7 {
        for dx in 0..7 {
            let expected =
                dx == 0 || dx == 6 || dy == 0 || dy == 6 || (2..=4).contains(&dx) && (2..=4).contains(&dy);
            if matrix[oy + dy][ox + dx] != expected {
                return false;
            }
        }
    }
    true
}

#[test]
fn encodes_address_as_valid_qr_matrix() {
    let matrix = encode_matrix("192.168.31.16:47821").expect("encode");
    let n = matrix.len();
    assert!(n >= 21 && n % 4 == 1);
    assert!(matrix.iter().all(|row| row.len() == n));
    // 左上、右上、左下三个角是标准 7×7 定位图形。
    assert!(is_finder(&matrix, 0, 0));
    assert!(is_finder(&matrix, n - 7, 0));
    assert!(is_finder(&matrix, 0, n - 7));
    // 定位图形周围留有白边（二维码能扫的前提）。
    assert!(!matrix[7][0] && !matrix[7][1] && !matrix[0][7] && !matrix[1][7]);
}

#[test]
fn different_text_produces_different_matrix() {
    let a = encode_matrix("192.168.31.16:47821").unwrap();
    let b = encode_matrix("192.168.1.8:47821").unwrap();
    assert_ne!(a, b);
}

#[test]
fn rejects_blank_text() {
    assert!(encode_matrix("   ").is_err());
    assert!(encode_matrix("").is_err());
}