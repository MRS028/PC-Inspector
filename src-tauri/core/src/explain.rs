//! What a finding means for a buyer, in words that need no technical knowledge. The texts are fixed for each rule,
//! so they never say more than the rule itself. See docs/ASSESSMENT_METHODOLOGY.md.

use crate::model::Status;

#[derive(Debug, Clone, Copy, Default)]
pub struct Explanation {
    /// What it means in daily use.
    pub meaning: &'static str,
    /// What the buyer can do about it.
    pub action: &'static str,
    /// A question for the seller; empty when there is nothing to ask.
    pub question: &'static str,
}

/// Rule ids of risks that do not come from a diagnostic.
pub const PHYSICAL: &str = "physical.";
pub const CLAIM: &str = "claim.";
pub const FIT: &str = "fit.";
pub const SPEED_DROP: &str = "benchmark.held";
pub const SLOW_DRIVE: &str = "benchmark.drive";
pub const SLOW_MEMORY: &str = "benchmark.memory";
pub const NEW_BUT_USED: &str = "deal.new_but_used";
pub const NO_WARRANTY: &str = "deal.no_warranty";
pub const LOW_PRICE: &str = "deal.low_price";

const HOT: Explanation = Explanation {
    meaning: "High heat makes a computer slow and loud, and wears it out sooner.",
    action: "Ask for the fan to be cleaned, then check again while the computer is working hard.",
    question: "When was the fan last cleaned?",
};

pub fn explain(id: &str, status: Status) -> Explanation {
    let critical = status == Status::Critical;
    let e = |meaning, action, question| Explanation { meaning, action, question };
    match id {
        _ if id.starts_with("storage.") && id.ends_with("health") => {
            if critical {
                e(
                    "The drive holds Windows and all your files. A drive in this state can stop working at any time.",
                    "Count the price of a new drive as part of the purchase, or choose another computer.",
                    "Will you replace the drive, or lower the price by the cost of a new one?",
                )
            } else {
                e(
                    "The drive still works, but it shows signs of wear or damage.",
                    "Never keep the only copy of your files on it. Ask for a lower price or a new drive.",
                    "The drive shows signs of wear. Can the price reflect that?",
                )
            }
        }
        "storage.events" => e(
            "Windows had trouble with a drive. The cause can be the drive, its cable or a USB stick.",
            "Copy a large file to the computer and run this check again. If there are new errors, let a technician look at it first.",
            "Did the computer ever freeze or lose files?",
        ),
        "battery.capacity" => e(
            "A laptop without a working battery switches off as soon as the charger is pulled out.",
            "Ask the seller to show the computer running without the charger.",
            "Where is the battery, and does it work?",
        ),
        _ if id.starts_with("battery.") && id.ends_with(".capacity") => {
            let meaning = if critical {
                "It runs only a short time without the charger and can switch off suddenly."
            } else {
                "Without the charger it runs clearly shorter than when it was new."
            };
            e(
                meaning,
                "Ask a shop what a new battery costs, and use that when you agree on a price.",
                "How long does it run without the charger? Was the battery ever replaced?",
            )
        }
        _ if id.starts_with("battery.") => e(
            "This is only the charge at this moment. It says nothing about the condition of the battery.",
            "Connect the charger, wait a few minutes and run the check again.",
            "",
        ),
        "memory.configuration" => e(
            "The computer does not use its memory (RAM) fully, so it can be slower than it should be.",
            "Ask a technician whether this is only a setting or a faulty module.",
            "Was memory (RAM) added or changed later?",
        ),
        "memory.test" => e(
            "Faulty memory (RAM) causes crashes and damaged files.",
            "Do not buy it before the memory has been replaced and the test passes.",
            "Does it freeze, restart by itself or show a blue screen?",
        ),
        "cpu.throttling" => e(
            "The processor is held back at this moment. On battery or in a power saving mode this is normal.",
            "Connect the charger, choose the normal power mode and run the check again.",
            "",
        ),
        "cpu.temperature" => HOT,
        _ if id.starts_with("gpu.") && id.ends_with(".temperature") => HOT,
        _ if id.starts_with("gpu.") => e(
            "Without the right driver nobody can tell whether the graphics part works.",
            "Ask the seller to install the manufacturer's driver, then check again.",
            "Can you install the right graphics driver now, so that I can see it working?",
        ),
        "system.hardware_errors" => e(
            "Windows noticed faults in the hardware itself. The computer can freeze or restart while you work.",
            "Let a technician look at it before you buy, or choose another computer.",
            "Does it freeze, restart by itself or show a blue screen?",
        ),
        "system.shutdowns" => e(
            "Several times the computer went off without shutting down. A power cut looks the same as a fault.",
            "Play a video for 15 minutes and see that the computer stays on.",
            "Why did it go off without shutting down?",
        ),
        "system.devices" => e(
            "A part or its driver does not work properly. This can be the sound, the Wi-Fi or the fingerprint reader.",
            "Look at Diagnostics to see which device it is, and ask the seller to fix it in front of you.",
            "Windows reports a device with a problem. Can you fix it now?",
        ),
        "system.security" => e(
            "Windows 11 may refuse to install, or a protection is only switched off.",
            "Ask the seller to switch it on in the firmware settings (BIOS) and check again.",
            "Can this computer run Windows 11 with all updates?",
        ),
        SPEED_DROP => e(
            "The computer gets slower when it works hard, for example in games or long video calls.",
            "Ask for cleaning and new thermal paste, then measure again.",
            HOT.question,
        ),
        SLOW_DRIVE => e(
            "Windows and programs start slowly, and copying files takes long.",
            "Connect the charger, close other programs and test again. If it stays slow, ask for a lower price.",
            "The drive is slow in the test. Is it the original drive?",
        ),
        SLOW_MEMORY => e(
            "The computer can be slower than others with the same parts.",
            "Connect the charger, close other programs and test again. If it stays slow, ask a technician.",
            "Was memory (RAM) added or changed later?",
        ),
        NEW_BUT_USED => e(
            "Somebody has already used this computer, or a part comes from another one.",
            "Do not pay the price of a new computer before this is explained.",
            "Why does a new computer have a used part?",
        ),
        NO_WARRANTY => e(
            "If it breaks, you pay for the repair yourself.",
            "Ask for a written warranty or a clearly lower price.",
            "Where are the warranty card and the invoice?",
        ),
        LOW_PRICE => e(
            "A very low price can mean a hidden fault or a stolen computer.",
            "Ask for the invoice and compare the serial number before you pay.",
            "Why is the price so low?",
        ),
        _ if id.starts_with(CLAIM) => e(
            "What the seller told you and what the computer reports are not the same.",
            "Show this to the seller. Pay only for what is really inside.",
            // Made from both values in `assessment`.
            "",
        ),
        _ if id.starts_with(FIT) => e(
            "The work you chose can feel slow, or a program may not run at all.",
            "See in the Upgrade advisor whether this part can be improved, or choose another computer.",
            "",
        ),
        _ if id.starts_with(PHYSICAL) => {
            if critical {
                e(
                    "You need this part every day. The computer is hard to use until it is repaired.",
                    "Ask a shop what the repair costs before you agree, or choose another computer.",
                    "",
                )
            } else {
                e(
                    "Something is wrong with this part, but the computer can still be used.",
                    "Decide whether you can live with it, and use it when you agree on a price.",
                    "",
                )
            }
        }
        _ => Explanation::default(),
    }
}
