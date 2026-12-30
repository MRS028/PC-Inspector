import type { Text } from "./i18n";

export type Assist = "screen" | "keyboard" | "touchpad" | "speaker" | "microphone" | "camera" | "wifi" | "bluetooth";

export interface PhysicalItem {
  id: string;
  title: Text;
  guide: Text;
  assist?: Assist;
}

/** Ids are stored in reports. Never rename one. */
export const PHYSICAL_ITEMS: { group: Text; items: PhysicalItem[] }[] = [
  {
    group: "Screen and input",
    items: [
      {
        id: "dead_pixels",
        title: "Dead pixels",
        guide: "Look for dots that stay dark or lit on every color.",
        assist: "screen",
      },
      {
        id: "colors",
        title: "Colors",
        guide: "Red, green and blue must fill the screen evenly, without a tint or lines.",
        assist: "screen",
      },
      {
        id: "uniformity",
        title: "Screen uniformity",
        guide: "On gray, look for bright edges, dark patches, pressure marks and burn-in.",
        assist: "screen",
      },
      {
        id: "keyboard",
        title: "Keyboard",
        guide: "Press every key once. Feel for sticking or loose keys.",
        assist: "keyboard",
      },
      {
        id: "touchpad",
        title: "Touchpad or mouse",
        guide: "Move, click left and right, scroll and drag.",
        assist: "touchpad",
      },
    ],
  },
  {
    group: "Sound and camera",
    items: [
      {
        id: "speakers",
        title: "Speakers",
        guide: "Listen for each side separately, and for rattling at low tones.",
        assist: "speaker",
      },
      {
        id: "microphone",
        title: "Microphone",
        guide: "Speak normally, then listen to the recording.",
        assist: "microphone",
      },
      { id: "webcam", title: "Webcam", guide: "The picture must be sharp and free of spots.", assist: "camera" },
      {
        id: "audio_jack",
        title: "Audio jack",
        guide: "Plug in headphones. Sound must reach both ears and not cut out when the plug turns.",
      },
    ],
  },
  {
    group: "Ports and wireless",
    items: [
      {
        id: "usb_ports",
        title: "USB ports",
        guide: "Try a USB stick in every port. It must fit firmly and be recognized.",
      },
      { id: "video_ports", title: "HDMI and DisplayPort", guide: "Connect a monitor or TV to each video port." },
      {
        id: "charging_port",
        title: "Charging port",
        guide: "Charging must start at once and not stop when the plug moves slightly.",
      },
      {
        id: "wifi",
        title: "Wi-Fi",
        guide: "The Wi-Fi adapter must connect to a network. A phone hotspot is enough.",
        assist: "wifi",
      },
      {
        id: "bluetooth",
        title: "Bluetooth",
        guide: "A Bluetooth adapter must be present. Pair a phone to be sure.",
        assist: "bluetooth",
      },
    ],
  },
  {
    group: "Body",
    items: [
      {
        id: "body",
        title: "Body condition",
        guide: "Look for cracks, dents, missing screws, swelling under the touchpad and signs of liquid.",
      },
      {
        id: "hinges",
        title: "Hinges",
        guide: "Open and close slowly. The lid must hold its position without creaking.",
      },
      {
        id: "fan_noise",
        title: "Fan noise",
        guide: "Run a CPU benchmark and listen for grinding, clicking or a fan that never starts.",
      },
    ],
  },
];

export const PHYSICAL_COUNT = PHYSICAL_ITEMS.reduce((n, g) => n + g.items.length, 0);

/** Keys that must be seen for the keyboard test to pass on its own. Fn and vendor keys never reach applications. */
export const KEY_ROWS: [code: string, label: string, width?: number][][] = [
  [
    ["Escape", "Esc"],
    ["F1", "F1"],
    ["F2", "F2"],
    ["F3", "F3"],
    ["F4", "F4"],
    ["F5", "F5"],
    ["F6", "F6"],
    ["F7", "F7"],
    ["F8", "F8"],
    ["F9", "F9"],
    ["F10", "F10"],
    ["F11", "F11"],
    ["F12", "F12"],
    ["Delete", "Del", 2],
  ],
  [
    ["Backquote", "`"],
    ["Digit1", "1"],
    ["Digit2", "2"],
    ["Digit3", "3"],
    ["Digit4", "4"],
    ["Digit5", "5"],
    ["Digit6", "6"],
    ["Digit7", "7"],
    ["Digit8", "8"],
    ["Digit9", "9"],
    ["Digit0", "0"],
    ["Minus", "-"],
    ["Equal", "="],
    ["Backspace", "Backspace", 2],
  ],
  [
    ["Tab", "Tab", 1.5],
    ["KeyQ", "Q"],
    ["KeyW", "W"],
    ["KeyE", "E"],
    ["KeyR", "R"],
    ["KeyT", "T"],
    ["KeyY", "Y"],
    ["KeyU", "U"],
    ["KeyI", "I"],
    ["KeyO", "O"],
    ["KeyP", "P"],
    ["BracketLeft", "["],
    ["BracketRight", "]"],
    ["Backslash", "\\", 1.5],
  ],
  [
    ["CapsLock", "Caps", 1.75],
    ["KeyA", "A"],
    ["KeyS", "S"],
    ["KeyD", "D"],
    ["KeyF", "F"],
    ["KeyG", "G"],
    ["KeyH", "H"],
    ["KeyJ", "J"],
    ["KeyK", "K"],
    ["KeyL", "L"],
    ["Semicolon", ";"],
    ["Quote", "'"],
    ["Enter", "Enter", 2.25],
  ],
  [
    ["ShiftLeft", "Shift", 2.25],
    ["KeyZ", "Z"],
    ["KeyX", "X"],
    ["KeyC", "C"],
    ["KeyV", "V"],
    ["KeyB", "B"],
    ["KeyN", "N"],
    ["KeyM", "M"],
    ["Comma", ","],
    ["Period", "."],
    ["Slash", "/"],
    ["ShiftRight", "Shift", 2.75],
  ],
  [
    ["ControlLeft", "Ctrl", 1.5],
    ["MetaLeft", "Win", 1.25],
    ["AltLeft", "Alt", 1.25],
    ["Space", "Space", 6],
    ["AltRight", "Alt", 1],
    ["ArrowLeft", "←"],
    ["ArrowUp", "↑"],
    ["ArrowDown", "↓"],
    ["ArrowRight", "→"],
  ],
];
/** Often combined with Fn, moved or left out on laptops, so not required. */
export const OPTIONAL_KEYS = new Set(["MetaLeft", "AltRight", "Backquote", "Backslash", "Delete"]);
