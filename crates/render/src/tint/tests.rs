use super::{Fit, colors};

/// 256 colors that cover all of the channels, evenly but coarsely.
fn palette() -> Vec<u8> {
    (0..=u8::MAX)
        .flat_map(|index| {
            let step = |shift: u8, steps: u8| (index >> shift) % steps;
            [step(5, 8) * 36, step(2, 8) * 36, step(0, 4) * 85, 255]
        })
        .collect()
}

fn row(change: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u8> {
    colors(&palette())
        .into_iter()
        .flat_map(|color| {
            let [red, green, blue] = change(color.to_array())
                .map(|channel| (channel * 255.0).round() as u8);
            [red, green, blue, 255]
        })
        .collect()
}

/// What becomes of a color that the palette lacks.
fn shown(row: &[u8]) -> [u8; 3] {
    let color = [0.82, 0.32, 0.11, 1.0];
    Fit::new(&palette()).matrix(row).map(|factors| {
        let sum: f32 = factors.iter().zip(color).map(|(a, b)| a * b).sum();
        (sum * 255.0).round() as u8
    })
}

#[test]
fn colors_beyond_the_palette_change_as_those_of_the_palette_do() {
    assert_eq!(shown(&palette()), [209, 82, 28]);
    assert_eq!(shown(&row(|color| color.map(|it| it / 2.0))), [105, 41, 14]);
    // A red tint, as when the player is hurt.
    let red =
        row(|[red, green, blue]| [red / 2.0 + 0.4, green / 2.0, blue / 2.0]);
    assert_eq!(shown(&red), [207, 41, 14]);
    // Invulnerability: inverted grays.
    let gray = row(|[red, green, blue]| {
        [1.0 - (0.3 * red + 0.59 * green + 0.11 * blue); 3]
    });
    assert_eq!(shown(&gray), [141; 3]);
    assert_eq!(shown(&[0, 0, 0, 255].repeat(256)), [0; 3]);
}

#[test]
fn a_palette_of_one_color_darkens_all_colors_alike() {
    let fit = Fit::new(&[200, 100, 50, 255].repeat(256));
    let [red, green, blue] = fit.matrix(&[100, 50, 25, 255].repeat(256));
    for (channel, factors) in [red, green, blue].iter().enumerate() {
        for (index, factor) in factors.iter().enumerate() {
            let expected = if index == channel { 0.5 } else { 0.0 };
            assert!((factor - expected).abs() < 0.001, "{factors:?}");
        }
    }
}
