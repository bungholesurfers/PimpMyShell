// ROCK's platform layer: Cro-Mag Rally as the PIMPBOX plays it. What the boot (Boot.cpp), the game (in the few places our
// patches touch), the stand-in for SDL (sdl_stand_in.c) and the link to the console (link.c) tell one another.
//
// Part of ROCK, a modified Cro-Mag Rally, under CC BY-NC-SA 4.0 as the game is: see ../LICENSE.md and ../NOTICE.md.

#pragma once

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Which OpenGL the game draws with (--gl, for tests): the graphics card's where there is one, or Microsoft's software one
// (GDI Generic) where that's all there is; or either, forced.
typedef enum
{
	PIMPBOX_GL_EITHER,
	PIMPBOX_GL_GPU,
	PIMPBOX_GL_SOFTWARE,
} PimpBoxGL;

// Dev-only (--dev-fall): where it falls over on purpose, as a graphics driver might, to try the console's falling back.
typedef enum
{
	PIMPBOX_DEV_FALL_NEVER,
	PIMPBOX_DEV_FALL_CARD_START,	// while the card's OpenGL starts, before it's said what it draws with
	PIMPBOX_DEV_FALL_CARD,			// at the first frame drawn with the card (in software, it doesn't)
	PIMPBOX_DEV_FALL_ANY,			// at the first frame drawn, whatever with
} PimpBoxDevFall;

// What the boot was told, for the rest of the layer.
typedef struct
{
	uintptr_t	pictures;		// the handle of the console's shared memory for the pictures (--pictures)
	PimpBoxGL	gl;
	bool		attract;		// started in the self-running demo: it stands still only once the first race is loaded
	// Dev-only (Boot.cpp): as if the card had no OpenGL, no framebuffer objects, no pixel-pack buffers; and falling over.
	bool			devNoCard, devNoFbo, devNoPbo;
	PimpBoxDevFall	devFall;
} PimpBoxOptions;


// ---------------------------------------------------------------------------------------------------------------------
// link.c: the console's side, as the game sees it (pms-pimpbox/LINK.md)

// Maps the pictures and starts hearing what the console says on stdin. False, having said why, if it can't.
bool PimpBox_Link(uintptr_t pictures);

// Puts a picture up for the console: `across` by `down` pixels as OpenGL reads them back (BGRA, the bottom row first).
void PimpBox_PutPicture(const uint8_t* bottomFirst, int across, int down);

// Whether the console's told it to rest (nobody's watching), and waiting until it's woken. It starts resting.
bool PimpBox_Resting(void);
void PimpBox_WaitUntilWoken(void);

// What the console has said since it was last asked: a key, the window opened or closed. Rest and Wake aren't among them.
typedef enum
{
	PIMPBOX_SAID_KEY = 1,
	PIMPBOX_SAID_OPENED = 3,
	PIMPBOX_SAID_CLOSED = 4,
} PimpBoxSaidKind;

typedef struct
{
	PimpBoxSaidKind	kind;
	bool			down;		// a key: going down, or coming up
	int				key;		// a key: its number, Doom's (the interface's table)
} PimpBoxSaid;

// Hands each thing said, oldest first, to `take`, which returns false to stop there: that one and those after it are kept
// for next time.
void PimpBox_Hear(bool (*take)(const PimpBoxSaid* said, void* context), void* context);


// ---------------------------------------------------------------------------------------------------------------------
// sdl_stand_in.c: what the boot sets up, and what the game tells the layer

void PimpBox_Configure(const PimpBoxOptions* options);

// Said on stderr, a line starting "pms-rock: ", for the console: its words are the interface's, exactly.
void PimpBox_Say(const char* format, ...);

// A race is about to be shown, loaded: said to the console ("racing"), and the first time, where a game that started
// resting stands still until it's woken.
void PimpBox_RaceBegins(void);

// Which race this is, counting from 1 as each begins (0 before the first): for what's said once a race (patch 0007's events).
int PimpBox_RaceNumber(void);

// The game can't go on (its fatal alert): it ends after this, and not with 0.
void PimpBox_FellOver(const char* why);
bool PimpBox_HasFallenOver(void);

// OpenGL's version ("4.6") and who made it ("NVIDIA", "AMD", "Intel", "Microsoft", ...), for the game's help screen: never
// the card's own name, nor its driver's version, which GL_RENDERER and GL_VERSION would show in a picture anybody might post.
const char* PimpBox_OpenGLVersion(void);
const char* PimpBox_OpenGLVendor(void);

#ifdef __cplusplus
}
#endif
