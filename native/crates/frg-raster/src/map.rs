// MediaPipe Face Landmarker (478 points) index to FormRig landmark name.
// Source: the canonical face mesh described in MediaPipe's Face Mesh documentation
// (https://github.com/google-ai-edge/mediapipe/blob/master/docs/solutions/face_mesh.md)
// and the published connection groups in mediapipe/tasks/python/vision/face_landmarker.py
// (FaceLandmarksConnections: LEFT_EYE, RIGHT_EYE, EYEBROWs, IRISes, NOSE, LIPS, FACE_OVAL).
// "Left" is the subject's own left, which is +X on a character facing +Z.

pub struct Target {
    pub name: &'static str,
    pub indices: &'static [usize],
    pub weight: f32,
}

const fn t(name: &'static str, indices: &'static [usize]) -> Target {
    Target { name, indices, weight: 1.0 }
}

const fn soft(name: &'static str, indices: &'static [usize], weight: f32) -> Target {
    Target { name, indices, weight }
}

static TABLE: &[Target] = &[
    t("forehead", &[151]),
    t("brow_l_inner", &[285, 336]),
    t("brow_l_mid", &[282, 334]),
    t("brow_l_outer", &[276, 300]),
    t("brow_r_inner", &[55, 107]),
    t("brow_r_mid", &[52, 105]),
    t("brow_r_outer", &[46, 70]),
    t("eye_l_inner", &[362]),
    t("eye_l_outer", &[263]),
    t("eye_l_upper", &[386]),
    t("eye_l_lower", &[374]),
    t("eye_r_inner", &[133]),
    t("eye_r_outer", &[33]),
    t("eye_r_upper", &[159]),
    t("eye_r_lower", &[145]),
    t("nose_bridge", &[6]),
    t("nose_tip", &[1]),
    t("nose_base", &[2]),
    t("nostril_l", &[327]),
    t("nostril_r", &[98]),
    t("cheek_l", &[280]),
    t("cheek_r", &[50]),
    t("mouth_l", &[291]),
    t("mouth_r", &[61]),
    t("mouth_center", &[13, 14]),
    t("lip_upper_mid", &[0]),
    t("lip_lower_mid", &[17]),
    t("lip_upper_l", &[267]),
    t("lip_upper_r", &[37]),
    t("lip_lower_l", &[314]),
    t("lip_lower_r", &[84]),
    t("chin", &[152]),
    t("jaw_l", &[288]),
    t("jaw_r", &[58]),
    soft("jaw_pivot_l", &[454], 0.6),
    soft("jaw_pivot_r", &[234], 0.6),
];

static EYES: [(&str, usize); 2] = [("eye_l_center", 473), ("eye_r_center", 468)];

pub fn table() -> &'static [Target] {
    TABLE
}

pub fn eye_centres() -> &'static [(&'static str, usize)] {
    &EYES
}
