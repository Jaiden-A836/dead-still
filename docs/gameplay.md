# Gameplay

## The time rule

The world runs at full speed only while you move, attack, dash or throw. Stand still and it slows to a crawl (5% speed, less with Dead Calm). Your own movement is never slowed. The `TIME` meter at the bottom shows the current speed, and the screen drains of color and the music drops in pitch as time stops.

## Floors

Each floor is a set of rooms and two-wide corridors built from a seed. Your lantern lights what you can see; tiles you have seen stay faintly visible. Enemies in darkness are hidden, though hunters show their eyes.

Kill everything and the hatch opens (follow the arrow at the screen edge). Step on it, pick one of three perks, and go down. Every fifth floor holds the Warden. If you take too long, stragglers crawl out of unlit rooms.

## Weapons

| Weapon | Notes |
| --- | --- |
| fists | short reach, big knockback and stun |
| cleaver `/` | strong melee |
| pistol `¬` | accurate, 9 rounds |
| shotgun `=` | seven pellets, 5 shells |
| rifle `≡` | fast, 22 rounds |
| lance `¦` | piercing beam, 4 charges |

Melee swings turn enemy bullets around (a parry). Throwing a weapon deals heavy damage and stuns; it lands on the floor to be picked up again. Walking over a weapon with empty hands grabs it.

## Enemies

| Enemy | Depth | Behavior |
| --- | --- | --- |
| crawler `c` | 1 | fast, in packs |
| hollow `h` | 1 | armed; keeps distance and shoots, then throws its gun |
| shambler `Z` | 2 | slow and tough |
| wretch `w` | 3 | spits bile from range |
| stalker `s` | 4 | unseen until close, then lunges |
| brute `B` | 6 | charges in a line; stuns itself on walls |
| warden `W` | every 5th | rings of bone, summons crawlers |

Every attack winds up first: the attacker flashes red and an aim line shows where it goes.

## Perks

Twelve perks, each stacking to a limit: more health, faster attacks, more ammo, harder throws, a wider lantern, healing on kills, ricochets, piercing rounds, deeper frozen time, stronger melee, faster dashes and more weapon drops.

## Scoring

Kills score by enemy, depth and combo (kills within three seconds of world time). Melee kills score ×1.5 and thrown kills ×2. The best score and depth are saved to `$XDG_DATA_HOME/dead-still/record` (or `~/.local/share/dead-still/record`).
