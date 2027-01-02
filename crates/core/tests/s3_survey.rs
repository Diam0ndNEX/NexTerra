//! S3.11: the survey table. One world's population, countries,
//! largest country, wars and collapses, over a hundred years.

use nexterra_core::world::World;

#[test]
fn survey_stats_of_two_worlds() {
    for seed in [7u64, 13] {
        let mut w = World::new(seed);
        for _ in 0..100 {
            for _ in 0..52 {
                w.step();
            }
        }
        let (population, countries, largest, wars, collapses) = w.survey_stats();
        assert!(population > 0, "seed {seed}: the world lives");
        assert!(largest <= 500, "seed {seed}: the largest country fits");
        assert!(
            countries >= 0 && (countries > 0 || largest == 0),
            "seed {seed}: countries and the largest agree"
        );
        let _ = (wars, collapses);
        assert!(w.balanced(), "seed {seed}: the books stay balanced");
    }
}