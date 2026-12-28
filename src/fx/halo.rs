//! Image HDR et halo lumineux (option graphique « Halo lumineux ») : phares,
//! feux, lave, néons et boosters débordent de lumière sur ce qui les entoure.
//!
//! D'habitude, une image HDR passe tout entière par une courbe qui la ramène
//! à l'écran : elle changerait les couleurs des ciels, de l'eau et des fumées,
//! dessinées telles qu'on les voit. Ici, chaque objet garde sa couleur finale
//! (entre 0 et 1), et seul ce qui brille vraiment dépasse 1 ; le halo n'est
//! calculé que sur ce qui dépasse. Pour cela, trois programmes de Bevy sont
//! modifiés au lancement (à revoir au changement de version) :
//! - `pbr_functions` : un objet ordinaire suit sa courbe tout de suite, et
//!   garde en plus ce qui dépasse `HALO_THRESHOLD`, et ce qu'il émet
//!   (`emissive`). Bevy oublie `emissive` pour une matière sans éclairage :
//!   voir `luminous`, dont la force est `HALO_DECOR` ;
//! - `pbr_fragment` : les ombres des creux (content/hollows.rs) ;
//! - `tonemapping` : la fin de l'image ne fait que ramener à l'écran ce qui
//!   dépasse 1, sans changer sa teinte. Le faire deux fois ne change rien :
//!   il le faut pour l'écran partagé, où chaque vue repasse sur l'image.
//!
//! Dans un shader à nous : `shine` (assets/shaders/halo.wgsl). Les réglages
//! voyagent dans `ColorGrading`, que ces programmes n'utilisent plus.

use crate::ui::backdrop::UiCamera;
use crate::*;
use bevy::core_pipeline::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::render::render_resource::{ShaderImport, Source};
use bevy::render::view::{ColorGrading, ColorGradingGlobal};

const SHADER: Handle<Shader> = Handle::weak_from_u128(0x5269_6e67_4861_6c6f_7301);

/// (le début, ce qu'on cherche, ce qu'on met à la place)
const PBR: (&str, &str) = (
    "#ifdef TONEMAP_IN_SHADER\n    output_color = tone_mapping(output_color, view_bindings::view.color_grading);",
    "#ifndef TONEMAP_IN_SHADER
    let raw = max(output_color.rgb, vec3(0.0));
    let shown = textureSampleLevel(view_bindings::dt_lut_texture, view_bindings::dt_lut_sampler, raw / (raw + 1.0) * (47.0 / 48.0) + 0.5 / 48.0, 0.0).rgb;
    let top = max(raw.r, max(raw.g, raw.b));
    let over = max(top - view_bindings::view.color_grading.exposure, 0.0);
    let own = pbr_input.material.emissive.rgb;
    var lamp = max(own.r, max(own.g, own.b));
    let sign = pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT | pbr_types::STANDARD_MATERIAL_FLAGS_ATTENUATION_ENABLED_BIT;
    if ((pbr_input.material.flags & sign) == sign) {
        lamp = view_bindings::view.color_grading.midtone_range.x;
    }
    let extra = raw / max(top, 0.0001) * (min(over, 1.0) + clamp(lamp - 0.25, 0.0, 1.0) * smoothstep(0.2, 0.6, top));
    output_color = vec4(shown + extra * view_bindings::view.color_grading.post_saturation, output_color.a);
#endif
#ifdef TONEMAP_IN_SHADER\n    output_color = tone_mapping(output_color, view_bindings::view.color_grading);",
);
const END: (&str, &str) = (
    "var output_rgb = tone_mapping(hdr_color, view.color_grading).rgb;",
    "var output_rgb = max(hdr_color.rgb, vec3(0.0));
    let top = max(output_rgb.r, max(output_rgb.g, output_rgb.b));
    if (top > 1.0) {
        output_rgb = mix(output_rgb / top, vec3(1.0), view.color_grading.hue * (1.0 - 1.0 / top));
    }",
);

/// Ombres des creux (content/hollows.rs) : gardées dans la transparence de la
/// couleur des sommets, elles assombrissent les matières opaques éclairées
const HOLLOWS: (&str, &str) = (
    "    pbr_input.material.base_color *= pbr_bindings::material.base_color;",
    "#ifndef PREPASS_PIPELINE
    let hollow = view.color_grading.midtone_range.y - 2.0;
    let other = pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS | pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT;
    if (hollow > 0.0 && (pbr_bindings::material.flags & other) == 0u) {
        let open = clamp(pbr_input.material.base_color.a, 0.2, 1.0);
        pbr_input.material.base_color = vec4(pbr_input.material.base_color.rgb * pow(open, hollow), 1.0);
    }
#endif
    pbr_input.material.base_color *= pbr_bindings::material.base_color;",
);

/// Vernis des voitures (fx/reflections.rs) : au-dessus de 0,8 (jamais atteint
/// ailleurs), le reflet d'une matière ne vaut que pour le ciel et les lampes.
/// La lumière ambiante, sans forme, y poserait un voile gris.
const VARNISH: (&str, &str) = (
    "    indirect_light += ambient::ambient_light(in.world_position, in.N, in.V, NdotV, diffuse_color, F0, perceptual_roughness, diffuse_occlusion);",
    "    let soft_F0 = calculate_F0(output_color.rgb, metallic, min(reflectance, max(1.6 - reflectance, 0.5)));
    indirect_light += ambient::ambient_light(in.world_position, in.N, in.V, NdotV, diffuse_color, soft_F0 * mix(vec3(1.0), tint, 0.75), perceptual_roughness, diffuse_occlusion);",
);

/// Et ce reflet prend la couleur de la peinture, comme sur une laque
/// métallisée : un nuage blanc y fait un éclat rouge sur une voiture rouge,
/// au lieu de la pâlir. Une peinture sombre reste sombre (0,2). Les vitres
/// (au-dessus de 1,3) gardent mieux les couleurs du ciel.
const TINTED: (&str, &str) = (
    "    let F0 = calculate_F0(output_color.rgb, metallic, reflectance);",
    "    let brightest = max(output_color.r, max(output_color.g, output_color.b));
    let colored = smoothstep(0.8, 0.85, reflectance) * (0.9 - 0.5 * smoothstep(1.3, 1.45, reflectance));
    let tint = mix(vec3(1.0), output_color.rgb / max(brightest, 0.2), colored);
    let F0 = calculate_F0(output_color.rgb, metallic, reflectance);",
);
/// Le sol donne aussi sa teinte au ciel qu'il reflète (boue mouillée, `sol.wgsl`),
/// par une valeur que Bevy réserve au verre : blanche, donc sans effet, ailleurs
const TINTED_SKY: (&str, &str) = ("            environment_light.specular * specular_occlusion;", "            environment_light.specular * specular_occlusion * tint * in.material.attenuation_color.rgb;");

/// Cette matière sans éclairage (`unlit`) est une lampe, une enseigne, une
/// fenêtre : elle a un halo. (Le réglage choisi pour le dire ne sert qu'au
/// verre, il ne change rien d'autre.)
pub(crate) fn luminous(m: StandardMaterial) -> StandardMaterial {
    StandardMaterial { attenuation_distance: 1.0, ..m }
}

/// Remplace un morceau d'un programme de Bevy (faux : il a changé)
fn patch(shader: &mut Shader, (from, to): (&str, &str)) -> bool {
    let Source::Wgsl(text) = &shader.source else { return false };
    // (selon la machine, les fichiers de Bevy ont des fins de ligne Windows)
    let text = text.replace("\r\n", "\n");
    if text.matches(from).count() != 1 {
        return false;
    }
    shader.source = Source::Wgsl(text.replace(from, to).into());
    true
}

pub(crate) fn setup_shaders(app: &mut App) {
    bevy::asset::load_internal_asset!(app, SHADER, "../../assets/shaders/halo.wgsl", Shader::from_wgsl);
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    let is_end = |s: &Shader| matches!(&s.source, Source::Wgsl(t) if t.contains("#define TONEMAPPING_PASS"));
    let find = |shaders: &Assets<Shader>, ok: &dyn Fn(&Shader) -> bool| shaders.iter().find(|(_, s)| ok(s)).map(|(id, _)| id);
    let pbr = find(&shaders, &|s| s.import_path == ShaderImport::Custom("bevy_pbr::pbr_functions".into()));
    let fragment = find(&shaders, &|s| s.import_path == ShaderImport::Custom("bevy_pbr::pbr_fragment".into()));
    let end = find(&shaders, &is_end);
    // (simulation sans fenêtre : ces programmes n'y sont pas)
    let (Some(pbr), Some(fragment), Some(end)) = (pbr, fragment, end) else { return };
    for (id, change) in [(pbr, PBR), (pbr, VARNISH), (pbr, TINTED), (pbr, TINTED_SKY), (fragment, HOLLOWS), (end, END)] {
        if !shaders.get_mut(id).is_some_and(|s| patch(s, change)) {
            error!("Halo lumineux : un programme de Bevy a changé, couleurs fausses (src/fx/halo.rs)");
        }
    }
}

/// L'option et ses réglages, sur les caméras du jeu (ni le reflet de la
/// vitrine, ni les vignettes du Garage)
pub(crate) fn apply_halo(
    mut commands: Commands,
    graphics: Res<Graphics>,
    mut cams: Query<(Entity, &mut Camera, Has<PlayerView>), Or<(With<PlayerView>, With<UiCamera>)>>,
    new: Query<(), Added<PlayerView>>,
    mut seen: Local<u64>,
) {
    let generation = knobs_generation();
    if *seen == generation && !graphics.is_changed() && new.is_empty() {
        return;
    }
    *seen = generation;
    for (e, mut cam, sees) in &mut cams {
        // (l'interface se dessine sur la même image que la 3D : même format,
        // sinon elle la recouvre)
        if cam.hdr != graphics.halo {
            cam.hdr = graphics.halo;
        }
        if !sees {
            continue;
        }
        // (au-delà de 2 : ombres des creux ; Bevy ne lit pas ce réglage)
        let hollows = if graphics.hollows { 2.0 + HOLLOW_SHADE.get() } else { 2.0 };
        if !graphics.halo {
            let global = ColorGradingGlobal { midtones_range: 0.2..hollows, ..default() };
            commands.entity(e).remove::<Bloom>().insert(ColorGrading { global, ..default() });
            continue;
        }
        commands.entity(e).insert((
            Bloom {
                intensity: HALO_STRENGTH.get(),
                low_frequency_boost: HALO_SPREAD.get(),
                prefilter: BloomPrefilter { threshold: 1.0, threshold_softness: 0.0 },
                composite_mode: BloomCompositeMode::Additive,
                ..Bloom::OLD_SCHOOL
            },
            ColorGrading {
                global: ColorGradingGlobal { exposure: HALO_THRESHOLD.get(), post_saturation: HALO_SOURCE.get(), hue: HALO_WHITE.get(), midtones_range: HALO_DECOR.get()..hollows, ..default() },
                ..default()
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les morceaux de Bevy que l'on remplace existent toujours, une seule fois
    #[test]
    fn bevy_programs_can_be_patched() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::window::WindowPlugin::default(), bevy::render::RenderPlugin { render_creation: bevy::render::settings::WgpuSettings { backends: None, ..default() }.into(), ..default() }, ImagePlugin::default()));
        app.add_plugins((bevy::core_pipeline::CorePipelinePlugin, bevy::pbr::PbrPlugin::default()));
        setup_shaders(&mut app);
        let shaders = app.world().resource::<Assets<Shader>>();
        for (_, to) in [PBR, VARNISH, TINTED, TINTED_SKY, HOLLOWS, END] {
            assert_eq!(shaders.iter().filter(|(_, s)| matches!(&s.source, Source::Wgsl(t) if t.contains(to))).count(), 1);
        }
    }
}
