// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rating {
    Rejected,
    #[default]
    Unrated,
    One,
    Two,
    Three,
    Four,
    Five,
}

impl Rating {
    #[must_use]
    pub fn up(self) -> Self {
        Self::try_from(i32::from(self) + 1).unwrap_or(self)
    }

    #[must_use]
    pub fn down(self) -> Self {
        Self::try_from(i32::from(self) - 1).unwrap_or(self)
    }
}

impl TryFrom<i32> for Rating {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Ok(match value {
            -1 => Self::Rejected,
            0 => Self::Unrated,
            1 => Self::One,
            2 => Self::Two,
            3 => Self::Three,
            4 => Self::Four,
            5 => Self::Five,
            other => return Err(other),
        })
    }
}

impl From<Rating> for i32 {
    fn from(rating: Rating) -> Self {
        match rating {
            Rating::Rejected => -1,
            Rating::Unrated => 0,
            Rating::One => 1,
            Rating::Two => 2,
            Rating::Three => 3,
            Rating::Four => 4,
            Rating::Five => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatingChange {
    Set(Rating),
    Up,
    Down,
}

impl RatingChange {
    #[must_use]
    pub fn apply(self, rating: Rating) -> Rating {
        match self {
            Self::Set(rating) => rating,
            Self::Up => rating.up(),
            Self::Down => rating.down(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_steps_saturate() {
        assert_eq!(Rating::One.down(), Rating::Unrated);
        assert_eq!(Rating::Unrated.down(), Rating::Rejected);
        assert_eq!(Rating::Rejected.down(), Rating::Rejected);
        assert_eq!(Rating::Rejected.up(), Rating::Unrated);
        assert_eq!(Rating::Five.up(), Rating::Five);
    }

    #[test]
    fn changes_apply_to_current_rating() {
        assert_eq!(RatingChange::Set(Rating::Two).apply(Rating::Five), Rating::Two);
        assert_eq!(RatingChange::Up.apply(Rating::Two), Rating::Three);
        assert_eq!(RatingChange::Down.apply(Rating::Unrated), Rating::Rejected);
    }
}
