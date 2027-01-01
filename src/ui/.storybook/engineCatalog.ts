// Generated from the engine's catalog by `cargo test -p lumeton-engine`. Do not edit.

import type { Catalog } from '../src/protocol/wireTypes';

export const ENGINE_CATALOG: Catalog = {
  "valueRanges": {
    "percent": {
      "min": 0.0,
      "max": 1.0,
      "integral": false,
      "unit": null
    },
    "noteValue": {
      "min": 1.0,
      "max": 64.0,
      "integral": true,
      "unit": null
    },
    "step": {
      "min": 0.0,
      "max": 2147483647.0,
      "integral": true,
      "unit": null
    },
    "milliseconds": {
      "min": 1.0,
      "max": 60000.0,
      "integral": true,
      "unit": "ms"
    },
    "seed": {
      "min": -2147483648.0,
      "max": 2147483647.0,
      "integral": true,
      "unit": null
    }
  },
  "nodes": [
    {
      "type": "Angle",
      "label": "Angle",
      "category": "space",
      "description": "The direction of the place X, Y from the center (0.5, 0.5), one full turn from 0 to 1. Straight toward Y 1 and the center itself give 0.5.",
      "pins": [
        {
          "name": "x",
          "label": "X",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "y",
          "label": "Y",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Radius",
      "label": "Radius",
      "category": "space",
      "description": "The distance of the place X, Y from the center (0.5, 0.5): 0 in the center, 1 at the middle of each edge and beyond.",
      "pins": [
        {
          "name": "x",
          "label": "X",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "y",
          "label": "Y",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Spread",
      "label": "Spread",
      "category": "space",
      "description": "The phase of each light, so the lights follow one after another: at Position 1 it runs behind Phase by Spread, a part of one cycle. Spread 0 gives every light the same phase.",
      "pins": [
        {
          "name": "phase",
          "label": "Phase",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "position",
          "label": "Position",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "spread",
          "label": "Spread",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "ChaseWindow",
      "label": "Chase Window",
      "category": "space",
      "description": "A window of Width neighboring lights that sweeps over all lights once per Phase cycle: Out is 1 inside it, 0 outside. Index says which light of how many each one is and needs a wire. The window wraps around the end.",
      "pins": [
        {
          "name": "index",
          "label": "Index",
          "kind": "lightIndex",
          "hue": false
        },
        {
          "name": "phase",
          "label": "Phase",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "width",
          "label": "Width",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 1
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "ChaseStep",
      "label": "Chase Step",
      "category": "space",
      "description": "A window of Width neighboring lights that moves on by one light per Step: Out is 1 inside it, 0 outside. Index says which light of how many each one is and needs a wire. The window wraps around the end.",
      "pins": [
        {
          "name": "index",
          "label": "Index",
          "kind": "lightIndex",
          "hue": false
        },
        {
          "name": "step",
          "label": "Step",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 0
          }
        },
        {
          "name": "width",
          "label": "Width",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 1
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Sine",
      "label": "Sine",
      "category": "wave",
      "description": "A sine wave over one Phase cycle, from 0.5 up to 1, down to 0 and back.",
      "pins": [
        {
          "name": "phase",
          "label": "Phase",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Triangle",
      "label": "Triangle",
      "category": "wave",
      "description": "A triangle wave: rises from 0 to 1 over the first half of Phase and falls back over the second.",
      "pins": [
        {
          "name": "phase",
          "label": "Phase",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Square",
      "label": "Square",
      "category": "wave",
      "description": "A square wave: 1 while Phase is below Duty, else 0.",
      "pins": [
        {
          "name": "phase",
          "label": "Phase",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "duty",
          "label": "Duty",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Random",
      "label": "Random",
      "category": "wave",
      "description": "A random level per place X, Y that each place keeps; without X and Y all lights share one. Seed picks another pattern.",
      "pins": [
        {
          "name": "x",
          "label": "X",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "y",
          "label": "Y",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ],
      "seed": 0
    },
    {
      "type": "RandomStep",
      "label": "Random Step",
      "category": "wave",
      "description": "A random level per place X, Y that changes with every count of Step; without X and Y all lights share one. The same Step, place and Seed always give the same level; Seed picks another pattern.",
      "pins": [
        {
          "name": "step",
          "label": "Step",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 0
          }
        },
        {
          "name": "x",
          "label": "X",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "y",
          "label": "Y",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ],
      "seed": 0
    },
    {
      "type": "PerlinNoise",
      "label": "Perlin Noise",
      "category": "wave",
      "description": "Smooth noise over X and Y. Grain sets 1 to 16 noise cells across 0 to 1; Seed picks another pattern.",
      "pins": [
        {
          "name": "x",
          "label": "X",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "y",
          "label": "Y",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "grain",
          "label": "Grain",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.2
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ],
      "seed": 0
    },
    {
      "type": "Multiply",
      "label": "Multiply",
      "category": "math",
      "description": "A times B.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Minimum",
      "label": "Minimum",
      "category": "math",
      "description": "The smaller of A and B.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Maximum",
      "label": "Maximum",
      "category": "math",
      "description": "The larger of A and B.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Invert",
      "label": "Invert",
      "category": "math",
      "description": "1 minus In.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Clamp",
      "label": "Clamp",
      "category": "math",
      "description": "Keeps In between Min and Max; if Min is above Max, the two swap.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "min",
          "label": "Min",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "max",
          "label": "Max",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Mix",
      "label": "Mix",
      "category": "math",
      "description": "Blends from A to B by Amount: 0 gives A, 1 gives B.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "amount",
          "label": "Amount",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Map",
      "label": "Map",
      "category": "math",
      "description": "Maps In from the range In min to In max onto Out min to Out max. Out stays within 0 to 1.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "inMin",
          "label": "In min",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "inMax",
          "label": "In max",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        },
        {
          "name": "outMin",
          "label": "Out min",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "outMax",
          "label": "Out max",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Curve",
      "label": "Curve",
      "category": "math",
      "description": "Bends In between 0 and 1, which stay where they are. Bend 0.5 leaves In straight; above it In stays low for longer, below it In rises early.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "bend",
          "label": "Bend",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Offset",
      "label": "Offset",
      "category": "math",
      "description": "Shifts In to either side: In plus Shift minus 0.5. Out stops at 0 and 1.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "shift",
          "label": "Shift",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "PhaseShift",
      "label": "Phase Shift",
      "category": "math",
      "description": "Moves a phase by Shift, a part of one cycle, wrapped back into 0 to 1.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "shift",
          "label": "Shift",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "PhaseRepeat",
      "label": "Phase Repeat",
      "category": "math",
      "description": "Runs a phase Count times where it ran once: In times Count, wrapped back into 0 to 1. Count 0 gives 0.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "count",
          "label": "Count",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 1
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Quantize",
      "label": "Quantize",
      "category": "math",
      "description": "Holds In on Steps even stairs, each at the value it starts at: 4 Steps give 0, 0.25, 0.5 and 0.75. Steps 0 gives 0.",
      "pins": [
        {
          "name": "input",
          "label": "In",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "steps",
          "label": "Steps",
          "kind": "step",
          "hue": false,
          "assign": {
            "step": 4
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Window",
      "label": "Window",
      "category": "math",
      "description": "1 inside a window of Width around Center, 0 outside. Feather is the part of the window its soft edge takes: 0 gives a hard edge, 1 a straight slope from the center. The width stays.",
      "pins": [
        {
          "name": "center",
          "label": "Center",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "pos",
          "label": "Position",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "width",
          "label": "Width",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.5
          }
        },
        {
          "name": "feather",
          "label": "Feather",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "LessThan",
      "label": "Less Than",
      "category": "math",
      "description": "1 if A is less than B, else 0.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "GreaterThan",
      "label": "Greater Than",
      "category": "math",
      "description": "1 if A is greater than B, else 0.",
      "pins": [
        {
          "name": "a",
          "label": "A",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "b",
          "label": "B",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "out",
          "label": "Out",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "ColorMix",
      "label": "Color Mix",
      "category": "color",
      "description": "Blends from color A to color B by Amount: 0 gives A, 1 gives B. The two mix like light: A goes out while B comes up, so colors far apart turn pale in between.",
      "pins": [
        {
          "name": "aHue",
          "label": "A Hue",
          "kind": "percent",
          "hue": true,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "aSaturation",
          "label": "A Sat",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        },
        {
          "name": "bHue",
          "label": "B Hue",
          "kind": "percent",
          "hue": true,
          "assign": {
            "percent": 0.0
          }
        },
        {
          "name": "bSaturation",
          "label": "B Sat",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 1.0
          }
        },
        {
          "name": "amount",
          "label": "Amount",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "hue",
          "label": "Hue",
          "kind": "percent",
          "hue": true
        },
        {
          "name": "saturation",
          "label": "Sat",
          "kind": "percent",
          "hue": false
        }
      ]
    },
    {
      "type": "Gradient",
      "label": "Gradient",
      "category": "color",
      "description": "The color at Position on the gradient, as Hue and Saturation. Between two stops their colors mix like light.",
      "pins": [
        {
          "name": "position",
          "label": "Position",
          "kind": "percent",
          "hue": false,
          "assign": {
            "percent": 0.0
          }
        }
      ],
      "results": [
        {
          "name": "hue",
          "label": "Hue",
          "kind": "percent",
          "hue": true
        },
        {
          "name": "saturation",
          "label": "Sat",
          "kind": "percent",
          "hue": false
        }
      ],
      "stops": [
        {
          "position": 0.0,
          "hue": 0.0,
          "saturation": 1.0
        },
        {
          "position": 0.33333334,
          "hue": 0.33333334,
          "saturation": 1.0
        },
        {
          "position": 0.6666667,
          "hue": 0.6666667,
          "saturation": 1.0
        },
        {
          "position": 1.0,
          "hue": 1.0,
          "saturation": 1.0
        }
      ]
    }
  ],
  "place": {
    "type": "Place",
    "description": "What the effect reads from each light, as its form says: nothing for a point, x for a line, x and y for an area, each from 0 to 1 and with its index, which light of how many the light is along it. The mode of a clip picks the axis of each and the direction it runs.",
    "forms": [
      {
        "form": "point",
        "results": []
      },
      {
        "form": "line",
        "results": [
          {
            "name": "x",
            "label": "X",
            "kind": "percent",
            "hue": false
          },
          {
            "name": "xIndex",
            "label": "X index",
            "kind": "lightIndex",
            "hue": false
          }
        ]
      },
      {
        "form": "area",
        "results": [
          {
            "name": "x",
            "label": "X",
            "kind": "percent",
            "hue": false
          },
          {
            "name": "xIndex",
            "label": "X index",
            "kind": "lightIndex",
            "hue": false
          },
          {
            "name": "y",
            "label": "Y",
            "kind": "percent",
            "hue": false
          },
          {
            "name": "yIndex",
            "label": "Y index",
            "kind": "lightIndex",
            "hue": false
          }
        ]
      }
    ],
    "axes": [
      {
        "axis": "column",
        "source": "grid",
        "counterpart": "width",
        "description": "along the group's grid, first column to last"
      },
      {
        "axis": "row",
        "source": "grid",
        "counterpart": "depth",
        "description": "along the group's grid, first row to last"
      },
      {
        "axis": "width",
        "source": "zone",
        "counterpart": "column",
        "description": "across the group's zone, left to right"
      },
      {
        "axis": "depth",
        "source": "zone",
        "counterpart": "row",
        "description": "into the group's zone, front to back"
      },
      {
        "axis": "height",
        "source": "zone",
        "counterpart": "row",
        "description": "up the group's zone, bottom to top"
      }
    ],
    "directions": [
      {
        "direction": "forward",
        "label": "forward",
        "description": "from the start of the axis to its end"
      },
      {
        "direction": "reverse",
        "label": "reverse",
        "description": "from the end of the axis to its start"
      },
      {
        "direction": "centerOut",
        "label": "center out",
        "description": "from the middle out to both ends"
      },
      {
        "direction": "edgesIn",
        "label": "edges in",
        "description": "from both ends in to the middle"
      }
    ]
  },
  "output": {
    "description": "What the effect gives each fixture, as its kind says: a dim level, the hue and saturation of a color, or pan and tilt with 50 % in the middle. While no pin has a wire, the effect leaves the light to the tracks above.",
    "types": [
      {
        "type": "dim",
        "pins": [
          {
            "name": "level",
            "label": "Level",
            "kind": "percent",
            "hue": false,
            "assign": {
              "percent": 1.0
            }
          }
        ]
      },
      {
        "type": "color",
        "pins": [
          {
            "name": "hue",
            "label": "Hue",
            "kind": "percent",
            "hue": true,
            "assign": {
              "percent": 0.0
            }
          },
          {
            "name": "saturation",
            "label": "Sat",
            "kind": "percent",
            "hue": false,
            "assign": {
              "percent": 1.0
            }
          }
        ]
      },
      {
        "type": "motion",
        "pins": [
          {
            "name": "pan",
            "label": "Pan",
            "kind": "percent",
            "hue": false,
            "assign": {
              "percent": 0.5
            }
          },
          {
            "name": "tilt",
            "label": "Tilt",
            "kind": "percent",
            "hue": false,
            "assign": {
              "percent": 0.5
            }
          }
        ]
      },
      {
        "type": "generic",
        "pins": [
          {
            "name": "level",
            "label": "Level",
            "kind": "percent",
            "hue": false,
            "assign": {
              "percent": 0.0
            }
          }
        ]
      }
    ]
  },
  "gradient": {
    "minStops": 2,
    "maxStops": 8
  },
  "control": {
    "description": "One parameter, a color two, that each clip that plays the effect sets itself. An effect has eight places for parameters.",
    "kinds": [
      {
        "kind": "level",
        "label": "Level",
        "description": "A level from 0 to 100 %.",
        "parameters": [
          {
            "name": "Level",
            "default": {
              "percent": 1.0
            }
          }
        ],
        "results": [
          {
            "name": "out",
            "label": "Out",
            "kind": "percent",
            "hue": false
          }
        ]
      },
      {
        "kind": "motion",
        "label": "Motion",
        "description": "A level around its middle, for pan and tilt: the middle is home, the knob turns to either side of it.",
        "parameters": [
          {
            "name": "Motion",
            "default": {
              "percent": 0.5
            }
          }
        ],
        "results": [
          {
            "name": "out",
            "label": "Out",
            "kind": "percent",
            "hue": false
          }
        ]
      },
      {
        "kind": "hue",
        "label": "Hue",
        "description": "A hue, once around the color circle.",
        "parameters": [
          {
            "name": "Hue",
            "default": {
              "percent": 0.0
            }
          }
        ],
        "results": [
          {
            "name": "out",
            "label": "Out",
            "kind": "percent",
            "hue": true
          }
        ]
      },
      {
        "kind": "color",
        "label": "Color",
        "description": "A color with two parameters, its hue and its saturation, each with a name of its own.",
        "parameters": [
          {
            "name": "Hue",
            "default": {
              "percent": 0.0
            }
          },
          {
            "name": "Sat",
            "default": {
              "percent": 1.0
            }
          }
        ],
        "results": [
          {
            "name": "hue",
            "label": "Hue",
            "kind": "percent",
            "hue": true
          },
          {
            "name": "saturation",
            "label": "Sat",
            "kind": "percent",
            "hue": false
          }
        ]
      },
      {
        "kind": "temperature",
        "label": "Temperature",
        "description": "A white from warm to cold, as hue and saturation: warm white at Warm 100 %, white at Neutral, cold white at Cold 100 %.",
        "parameters": [
          {
            "name": "Temperature",
            "default": {
              "percent": 0.5
            }
          }
        ],
        "results": [
          {
            "name": "hue",
            "label": "Hue",
            "kind": "percent",
            "hue": true
          },
          {
            "name": "saturation",
            "label": "Sat",
            "kind": "percent",
            "hue": false
          }
        ]
      },
      {
        "kind": "step",
        "label": "Step",
        "description": "A whole number from 0, such as the width of a chase.",
        "parameters": [
          {
            "name": "Step",
            "default": {
              "step": 1
            }
          }
        ],
        "results": [
          {
            "name": "out",
            "label": "Out",
            "kind": "step",
            "hue": false
          }
        ]
      },
      {
        "kind": "beatCycle",
        "label": "Beat Cycle",
        "description": "Cycles with the song, once per its duration, a note value: phase runs from 0 to 1 each cycle, step counts the whole cycles so far. Follows tempo changes.",
        "parameters": [
          {
            "name": "Rate",
            "default": {
              "noteValue": {
                "numerator": 1,
                "denominator": 1
              }
            }
          }
        ],
        "results": [
          {
            "name": "phase",
            "label": "Phase",
            "kind": "percent",
            "hue": false
          },
          {
            "name": "step",
            "label": "Step",
            "kind": "step",
            "hue": false
          }
        ]
      },
      {
        "kind": "timeCycle",
        "label": "Time Cycle",
        "description": "Cycles in clock time, once per its duration in milliseconds, whatever the tempo: phase runs from 0 to 1 each cycle, step counts the whole cycles so far.",
        "parameters": [
          {
            "name": "Speed",
            "default": {
              "milliseconds": 1000
            }
          }
        ],
        "results": [
          {
            "name": "phase",
            "label": "Phase",
            "kind": "percent",
            "hue": false
          },
          {
            "name": "step",
            "label": "Step",
            "kind": "step",
            "hue": false
          }
        ]
      }
    ],
    "maxParameters": 8
  },
  "fixtureType": {
    "mixerColors": [
      "red",
      "green",
      "blue",
      "cyan",
      "magenta",
      "yellow",
      "amber",
      "lime",
      "indigo",
      "blueGreen",
      "pink",
      "white",
      "warmWhite",
      "coldWhite"
    ],
    "maxChannels": 512
  },
  "program": {
    "minBpm": 40.0,
    "maxBpm": 240.0,
    "minMeterNumerator": 1,
    "maxMeterNumerator": 99,
    "meterDenominators": [
      1,
      2,
      4,
      8,
      16
    ],
    "maxTracks": 64,
    "maxPerformRows": 64
  },
  "blendModes": {
    "dim": [
      "override",
      "lighten",
      "darken",
      "screen"
    ],
    "color": [
      "override",
      "additive"
    ],
    "motion": [
      "override",
      "relative"
    ],
    "scene": [
      "override"
    ],
    "generic": [
      "override"
    ]
  },
  "show": {
    "minStageSize": 1.0,
    "firstAddress": 1,
    "lastAddress": 512,
    "firstFixtureNumber": 1,
    "lastFixtureNumber": 99999,
    "maxGroupCells": 512
  },
  "prefs": {
    "minTickHz": 1.0,
    "maxTickHz": 60.0,
    "defaultTickHz": 44.0,
    "minLightAheadMs": -300,
    "maxLightAheadMs": 300,
    "defaultLightAheadMs": 30,
    "firstMidiChannel": 1,
    "lastMidiChannel": 16
  },
  "mixerKnobs": {
    "speedSteps": [
      0.25,
      0.5,
      1.0,
      2.0,
      4.0
    ],
    "maxScale": 2.0,
    "maxHueShift": 0.5
  }
};
