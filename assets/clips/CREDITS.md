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

CMU Graphics Lab Motion Capture Database: its FAQ (http://mocap.cs.cmu.edu/faqs.php) allows copying, modification and redistribution without permission, but the official site publishes ASF/AMC only; BVH conversions are third party. No CMU clip is bundled.
