# Bundled motion clips

Six clips from the 100STYLE dataset, copied from the official page https://www.ianxmason.com/100style/ (data on Zenodo, record 8127870).

Licence: Creative Commons Attribution 4.0 International, http://creativecommons.org/licenses/by/4.0/ (stated on the official page).

Required attribution (from the page): "The 100STYLE Dataset - Ian Mason". Academic users are asked to cite Mason, Starke and Komura, "Real-Time Style Modelling of Human Locomotion via Feature-Wise Transformations and Local Motion Phases", Proceedings of the ACM on Computer Graphics and Interactive Techniques 5(1), 2022, doi 10.1145/3522618.

Changes: each file is the original Xsens BVH (60 fps, 28 bone skeleton) cut to 299 consecutive frames; the hierarchy and the frame values are unmodified, only the Frames count was updated. No other edit.

| File | Source file | Frames kept (0 based) |
| --- | --- | --- |
| Walk_Forward.bvh | Neutral_FW.bvh | 2000 to 2298 |
| Run_Forward.bvh | Neutral_FR.bvh | 1500 to 1798 |
| Idle.bvh | Neutral_ID.bvh | 600 to 898 |
| Jump_TwoFoot.bvh | TwoFootJump_FW.bvh | 577 to 875 (around the highest hip height) |
| Crouch.bvh | Crouched_ID.bvh | 380 to 678 |
| Reach_Up.bvh | ArmsAboveHead_ID.bvh | 150 to 448 |

## CMU Graphics Lab Motion Capture Database

Five trials in `cmu/`, each an unmodified copy (fetched over http from http://mocap.cs.cmu.edu/subjects/) of the AMC motion plus the ASF skeleton of its subject. Both files are CMU's own format (Acclaim ASF/AMC, 120 fps); FormRig reads them directly and converts on import, so the converted clip exists only in the user's document.

Licence wording, read on the official site on 2026-11-02:

- FAQ, http://mocap.cs.cmu.edu/faqs.php, "How can I use this data?": "The motion capture data may be copied, modified, or redistributed without permission."
- Home page, http://mocap.cs.cmu.edu/: "This dataset of motions is free for all uses." and "This data is free for use in research projects. You may include this data in commercially-sold products, but you may not resell this data directly, even in converted form."
- Acknowledgement the site asks for (same page): "The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217." It also asks that a citation of any published paper be sent to jkh+mocap@cs.cmu.edu.
- FAQ, "Disclaimers": "Disclaimer 1: We do not guarantee the quality of the data."

Changes: none to the files. The home page notes that the toe and hand joints tend to be noisy and that the finger and thumb joints are not captured, so FormRig does not map fingers.

| Files | Subject (CMU description) | Trial |
| --- | --- | --- |
| 16.asf, 16_21.amc | 16 (run, jump, walk) | 21, walk |
| 16.asf, 16_35.amc | 16 (run, jump, walk) | 35, run/jog |
| 16.asf, 16_05.amc | 16 (run, jump, walk) | 5, forward jump |
| 143.asf, 143_34.amc | 143 (General Subject Capture) | 34, Chicken Dance |
| 141.asf, 141_16.amc | 141 (General Subject Capture) | 16, Wave Hello |
