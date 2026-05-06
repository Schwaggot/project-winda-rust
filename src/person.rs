use rand::RngExt;

use crate::name_generator::NameGenerator;

#[derive(Copy, Clone, PartialEq)]
pub(crate) enum Gender {
    Male,
    Female,
}

pub(crate) struct Person {
    pub(crate) name: String,
    pub(crate) gender: Gender,
    pub(crate) age: u8,
    pub(crate) weight: f32,
    pub(crate) height: f32,
}

pub(crate) struct PersonBuilder {
    name_generator: NameGenerator,
}

impl PersonBuilder {
    pub fn new() -> PersonBuilder {
        PersonBuilder {
            name_generator: NameGenerator::new(),
        }
    }

    pub(crate) fn finish(self) -> Person {
        let mut rng = rand::rng();

        let gender = if rng.random_range(0..=1) == 0 {
            Gender::Male
        } else {
            Gender::Female
        };

        let name = self.name_generator.generate_name(gender);

        // age between 6 (capable of walking and pressing elevator buttons) and
        // 99 (still able to walk on its own).
        let age = rng.random_range(6..=99);

        // TODO: derive height from age + gender rather than uniform.
        let height = rng.random_range(1.50..=1.90);

        // Weight from height + gender via the Hamwi method,
        // https://en.wikipedia.org/wiki/Human_body_weight#Hamwi_method
        // TODO: add variation.
        let weight = if gender == Gender::Male {
            48.0 + 1.1 * (height - 1.52) * 100.0
        } else {
            45.4 + 0.9 * (height - 1.52) * 100.0
        };

        Person {
            name,
            gender,
            age,
            weight,
            height,
        }
    }
}
