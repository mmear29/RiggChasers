// Ce qui brille plus que le blanc de l'écran (src/fx/halo.rs) : son halo se
// calcule d'après ce qui dépasse 1. À appeler sur la couleur finale d'une
// chose qui éclaire vraiment (feu, lave, néon).

#define_import_path ring_racers::halo
#import bevy_pbr::mesh_view_bindings::view

// Seules les teintes déjà vives dépassent ; les autres ne changent pas. La
// couleur affichée reste la même : `show`, dans halo.rs, la ramène à l'écran.
fn shine(c: vec3<f32>) -> vec3<f32> {
#ifdef TONEMAP_IN_SHADER
    // (option « Halo lumineux » éteinte, reflet de la vitrine)
    return c;
#else
    let top = max(c.r, max(c.g, c.b));
    // (un orange éclaire moins qu'un jaune ou qu'un blanc)
    let light = 0.15 + 0.85 * dot(c, vec3(0.2126, 0.7152, 0.0722));
    return c * (1.0 + view.color_grading.post_saturation * light * smoothstep(0.82, 1.0, top));
#endif
}
