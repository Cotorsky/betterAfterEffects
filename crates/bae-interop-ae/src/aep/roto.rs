//! Stable IDs for named Roto Brush parameters. AE stores stroke data inside
//! a property group and a text record alongside the effect. Carry both on
//! the effect instance so a fresh AEP can be written without the source.

pub(super) const EFFECT: &str = "ADBE Samurai";
/// The indexed group containing AE paint atoms.
pub(super) const STROKES: &str = "ADBE Samurai Strokes Group";
/// The effect's attributes with that text and with the inside of that group.
pub(super) const TEXT: &str = "ae:rotoText";
pub(super) const KEPT: &str = "ae:rotoStrokes";
/// Said of a brush with strokes when its project is opened.
pub(super) const MATTE_NOTICE: &str = "AE strokes are preserved. BAE computes its own matte for supported selections. Edges may differ.";

pub(super) const PARAMS: [(&str, i32); 49] = [
    ("/propagation_method", 1),
    ("/fm_quality", 2),
    ("/roto brush propagation", 3),
    ("/winsize", 4),
    ("/viewsearchregion", 5),
    ("/use_adobecut_too", 6),
    ("/staticdamping", 7),
    ("/dynamicdamping", 8),
    ("/edgedetection", 9),
    ("/enfromulate", 10),
    ("/10", 11),
    ("/invertforegroundbackground", 12),
    ("/rmrefinematteenable", 13),
    ("/refine_rb_groupstart", 14),
    ("/spatialsmoothing2", 15),
    ("/spatialsoftness2", 16),
    ("/rmshiftedges", 17),
    ("/rmreducechatter", 18),
    ("/18", 19),
    ("/renderHB", 20),
    ("/baserefineedgeradius", 21),
    ("/rmrefinematte2enable", 22),
    ("/refine_hb_groupstart", 23),
    ("/HBspatialsmoothing", 24),
    ("/HBspatialsoftness2", 25),
    ("/HBspatialcontrast", 26),
    ("/HBspatialchoke", 27),
    ("/chatter_reduction2", 28),
    ("/rm2reducechatter", 29),
    ("/29", 30),
    ("/rmusemotionblur", 31),
    ("/mblur_groupstart", 32),
    ("/rmsamplesperframe", 33),
    ("/rmshutterangle", 34),
    ("/rmhigherquality", 35),
    ("/35", 36),
    ("/rmcleanedgecolors", 37),
    ("/decontam_groupstart", 38),
    ("/rmcleaningamount", 39),
    ("/rmextendedcleaning", 40),
    ("/rmadditionalcleaningradius", 41),
    ("/rmviewedgecleaningmap", 42),
    ("/42", 43),
    // AE 27 inserted another quality control after /fm_quality. This also
    // renumbered all five group terminators. Keep their exact match names
    // and serialize in source parT order. ID 44 belongs to the Strokes
    // display row in the BAE inspector.
    ("/mk_quality", 45),
    ("/11", 46),
    ("/19", 47),
    ("/30", 48),
    ("/36", 49),
    ("/43", 50),
];
