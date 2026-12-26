//! Words that are cut off, and words that lie over others.
use super::*;

/// A box with words in it.
fn words(said: &str, style: &str) -> El<String, TextInput, ()> {
    el::<_, TextInput, ()>("div", said.to_owned()).attr("style", style.to_owned())
}

/// What is found, without how much of it there is.
fn unread(make: Make) -> Vec<(String, String)> {
    let findings = report(make, &[]).findings.into_iter();
    let words = findings.filter(|found| found.rule == Rule::Words);
    let words = words.map(|found| {
        let measured = found.measured.split_whitespace();
        let is_amount = |word: &&str| word.parse::<u32>().is_ok();
        let measured: Vec<_> = measured.filter(|word| !is_amount(word)).collect();
        (found.name, measured.join(" "))
    });
    words.collect()
}

fn assert_unread(cases: &[(Make, &[(&str, &str)])]) {
    for (at, (make, wanted)) in cases.iter().enumerate() {
        let found = unread(*make);
        let found: Vec<_> = found
            .iter()
            .map(|(name, said)| (&**name, &**said))
            .collect();
        assert_eq!(found, *wanted, "{at}");
    }
}

#[test]
fn words_that_a_box_cuts_off_are_found() {
    const LONG: &str = "Paint the shed before it rains";
    const NARROW: &str = "width:60px;white-space:nowrap;";
    fn within(
        inner: impl meristem::ViewSequence<TextInput, (), GenetCtx, GenetElement>,
        style: &str,
    ) -> Built {
        page(el::<_, TextInput, ()>("div", inner).attr("style", style.to_owned()))
    }
    let wide = "has px of its words' width cut off, and nothing says so";
    let high = "has px of its words' height cut off, and nothing says so";
    assert_unread(&[
        (
            |_| page(words(LONG, &format!("{NARROW}overflow:hidden"))),
            &[(LONG, wide)],
        ),
        (
            |_| page(words(LONG, &format!("{NARROW}overflow:auto"))),
            &[],
        ),
        (|_| page(words(LONG, NARROW)), &[]),
        (|_| page(words(LONG, "width:300px;overflow:hidden")), &[]),
        (
            |_| {
                page(words(
                    "Paint",
                    "height:12px;line-height:24px;overflow:hidden",
                ))
            },
            &[("Paint", high)],
        ),
        (
            |_| {
                page(words(
                    "Paint",
                    "height:20px;line-height:24px;overflow:hidden",
                ))
            },
            &[],
        ),
        // The second line is gone.
        (
            |_| {
                page(words(
                    LONG,
                    "width:120px;height:20px;line-height:20px;overflow:hidden",
                ))
            },
            &[(LONG, high)],
        ),
        // Only a screen reader reads this.
        (
            |_| {
                page(words(
                    LONG,
                    "position:absolute;width:1px;height:1px;overflow:hidden",
                ))
            },
            &[],
        ),
        // Another box took all the room.
        (
            |_| {
                let squeezed = "flex:1 1 0;min-width:0;overflow:hidden;white-space:nowrap";
                let row = (
                    words(LONG, squeezed),
                    words("Close", "flex:none;width:80px"),
                );
                within(row, "display:flex;width:80px")
            },
            &[(LONG, wide)],
        ),
        // The app moves what is in there.
        (
            |_| {
                let long = words(LONG, "width:300px;white-space:nowrap");
                let row =
                    el::<_, TextInput, ()>("div", long).attr("style", "width:60px;overflow:hidden");
                page(on_wheel(row, |_: &mut TextInput, _| ()))
            },
            &[],
        ),
        // The button is cut off as a whole, which another rule finds.
        (
            |_| {
                within(
                    press("Paint").attr("style", "margin-left:80px"),
                    "width:100px;overflow:hidden",
                )
            },
            &[],
        ),
        (
            |_| page(words("\u{2192}", "width:4px;overflow:hidden")),
            &[],
        ),
        (
            |_| {
                page(words(
                    LONG,
                    &format!("{NARROW}overflow:hidden;visibility:hidden"),
                ))
            },
            &[],
        ),
    ]);
}

#[test]
fn words_over_others_are_found() {
    const OVER: &str = "position:absolute;left:0;top:0;white-space:nowrap;";
    fn two(under: &str, over: &str) -> Built {
        let under = words("Paint the shed", &format!("{OVER}{under}"));
        page((under, words("Mend the gate", &format!("{OVER}{over}"))))
    }
    let across = r#"has the words "Mend the gate" painted across its own"#;
    let found: &[(&str, &str)] = &[("Paint the shed", across)];
    assert_unread(&[
        (|_| two("", ""), found),
        (|_| two("", "background:#fff"), &[]),
        (|_| two("", "background:rgba(255,255,255,0.8)"), found),
        (|_| two("", "opacity:0"), &[]),
        (|_| two("", "top:20px"), &[]),
        (|_| two("", "top:6px"), found),
        (|_| two("", "left:90px"), found),
        (|_| two("width:200px", "left:200px"), &[]),
        // What a box in between hides isn't seen under the other.
        (
            |_| {
                let lid = words("", &format!("{OVER}background:#fff"));
                let over = words("Mend the gate", OVER);
                page((words("Paint the shed", OVER), lid, over))
            },
            &[],
        ),
        // The lines of one text can lie over each other too.
        (
            |_| {
                page(words(
                    "Paint the shed",
                    "margin-top:20px;width:40px;line-height:5px",
                ))
            },
            &[(
                "Paint the shed",
                r#"has the words "Paint the shed" painted across its own"#,
            )],
        ),
        (
            |_| page(words("Paint the shed", "text-shadow:1px 1px #ccc")),
            &[],
        ),
    ]);
}
