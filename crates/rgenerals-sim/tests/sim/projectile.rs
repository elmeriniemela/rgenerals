//! ShouldProjectileCollideWith collision masks.
use rgenerals_sim::projectile;

#[test]
fn collision_masks_follow_should_projectile_collide_with() {
    use projectile::{COLLIDE_STRUCTURES, COLLIDE_WALLS, Other, should_collide};
    let mask = COLLIDE_STRUCTURES | COLLIDE_WALLS;
    let enemy_structure = Other {
        enemy: true,
        structure: true,
        ..Default::default()
    };
    assert!(should_collide(mask, &enemy_structure));
    // "Structures" excludes the shell controller's own; walls always count.
    let own = Other {
        ally: true,
        structure: true,
        controlled_by_shell_player: true,
        ..Default::default()
    };
    assert!(!should_collide(mask, &own));
    assert!(should_collide(mask, &Other { wall: true, ..own }));
    // Units never stop a structures/walls shell.
    assert!(!should_collide(
        mask,
        &Other {
            enemy: true,
            ..Default::default()
        }
    ));
}
