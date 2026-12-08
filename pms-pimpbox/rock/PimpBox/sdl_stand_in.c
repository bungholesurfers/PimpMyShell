// ROCK's stand-in for SDL 3: the functions Cro-Mag Rally and Pomme call, done here, so that there's no SDL3.dll and nothing
// of SDL's but its headers (zlib), which say what the types and numbers are.
//
// - The window is a hidden one, never shown and never in front, that's only there for an OpenGL context: the graphics
//   card's, drawing 640x400 into a framebuffer object and read back through two pixel-pack buffers, a frame late, so that
//   nothing waits for the card; or, where that's all there is, Microsoft's own software OpenGL 1.1 ("GDI Generic"), drawing
//   320x200 on the window, which is as big as it can draw at 30 frames a second on a third of a core.
// - Whatever the card's OpenGL hasn't got, or gets wrong, it does without, a step at a time: no framebuffer objects (or one
//   that draws nothing that comes back), the hidden window's own back buffer; no pixel-pack buffers (or ones that fail), each
//   frame read back as it's finished; and a card whose picture never comes back at all, software. Each step is checked by
//   reading back a colour it's just drawn, and said on stderr: which way it went, OpenGL's version and its vendor, never the
//   card's name. An error of OpenGL's in reading back is never left for the game to find (it ends at any it sees).
// - Each frame goes up in the console's shared memory (link.c), paced at 30 a second, as there's no vsync off screen.
// - The keyboard is what the console says (Doom's key numbers, in the interface's table) in SDL's scancodes. Closing the
//   console's window pauses a race being played; opening it carries on with one that was paused that way.
// - Told to rest, it stands still at the end of a frame until it's woken: but while it's first loading, it carries on, so
//   that the first race is ready when somebody watches.
// - No sound device: an audio stream that's never pulled, so nothing's mixed. No gamepads, mouse, cursor or message boxes
//   (what a box would say goes to stderr).
//
// Part of ROCK, a modified Cro-Mag Rally, under CC BY-NC-SA 4.0 as the game is: see ../LICENSE.md and ../NOTICE.md.

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <GL/gl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>

#include <SDL3/SDL.h>

#include "pimpbox.h"

// The game's own state, which says whether a race is being played, and paused (Main.c, Paused.c): Pomme's Boolean is a byte.
extern uint8_t gIsInGame, gIsSelfRunningDemo, gGamePaused;

static PimpBoxOptions	gOptions;

// Until the first race is loaded, a game that's resting carries on loading (it draws, but nothing's put up or waited for).
// Started not in the self-running demo, it's loaded as soon as it's drawing anything.
static bool				gLoaded;

void PimpBox_Configure(const PimpBoxOptions* options)
{
	gOptions = *options;
	gLoaded = !options->attract;
}

// ---------------------------------------------------------------------------------------------------------------------
// Saying things: lines on stderr

static void SayLine(const char* prefix, const char* format, va_list args)
{
	char line[2048];
	int at = snprintf(line, sizeof(line), "%s", prefix);
	int n = vsnprintf(line + at, sizeof(line) - at - 1, format, args);
	n = n < 0 ? at : at + n;
	if (n > (int) sizeof(line) - 2)
		n = (int) sizeof(line) - 2;
	// One line, whatever it says.
	for (int i = at; i < n; i++)
		if (line[i] == '\n' || line[i] == '\r')
			line[i] = ' ';
	line[n++] = '\n';
	HANDLE err = GetStdHandle(STD_ERROR_HANDLE);
	DWORD wrote;
	if (err && err != INVALID_HANDLE_VALUE)
		WriteFile(err, line, (DWORD) n, &wrote, NULL);
}

void PimpBox_Say(const char* format, ...)
{
	va_list args;
	va_start(args, format);
	SayLine("pms-rock: ", format, args);
	va_end(args);
}

static volatile LONG gFellOver;

void PimpBox_FellOver(const char* why)
{
	InterlockedExchange(&gFellOver, 1);
	PimpBox_Say("the game can't go on: %s", why ? why : "(it didn't say why)");
}

bool PimpBox_HasFallenOver(void)
{
	return gFellOver != 0;
}

// ---------------------------------------------------------------------------------------------------------------------
// Racing, resting

static int gRaces;

int PimpBox_RaceNumber(void)
{
	return gRaces;
}

// Each race, once it's loaded: and resting, it waits there, so that the first starts when somebody's watching.
void PimpBox_RaceBegins(void)
{
	gRaces++;
	PimpBox_Say("racing");
	gLoaded = true;
	if (PimpBox_Resting())
		PimpBox_WaitUntilWoken();
}

// ---------------------------------------------------------------------------------------------------------------------
// The keyboard: what the console says, in SDL's scancodes

static bool			gHeld[SDL_SCANCODE_COUNT];		// what the console says is down
static bool			gKeys[SDL_SCANCODE_COUNT];		// what the game sees: that, and a tap of our own
static bool			gDownThisFrame[SDL_SCANCODE_COUNT];
static int			gTapEscape;						// frames left of Esc tapped for the game's pause: 2, 1, 0
static bool			gWePaused;						// closing the console's window paused the race
static bool			gResumeWanted;					// and opening it again wants it carried on, once the pause is seen

// Doom's key numbers, as the console sends them (the interface's table), as the game's keys. Ctrl is Doom's fire and throws
// forward; Space is Doom's use and brakes (and chooses, in menus); Alt throws back; Shift looks behind; Enter's the camera
// (and chooses); Esc pauses, and goes back; the arrows and W, A, S, D drive and steer, and move about menus.
static SDL_Scancode FromDoomKey(int key)
{
	if (key >= 'a' && key <= 'z') return (SDL_Scancode) (SDL_SCANCODE_A + (key - 'a'));
	if (key >= '1' && key <= '9') return (SDL_Scancode) (SDL_SCANCODE_1 + (key - '1'));
	if (key >= 0xbb && key <= 0xc4) return (SDL_Scancode) (SDL_SCANCODE_F1 + (key - 0xbb));
	switch (key)
	{
		case '0':	return SDL_SCANCODE_0;
		case 0xae:	return SDL_SCANCODE_RIGHT;
		case 0xac:	return SDL_SCANCODE_LEFT;
		case 0xad:	return SDL_SCANCODE_UP;
		case 0xaf:	return SDL_SCANCODE_DOWN;
		case 0xa3:	return SDL_SCANCODE_LCTRL;		// Doom's fire: throw forward
		case 0xa2:	return SDL_SCANCODE_SPACE;		// Doom's use: brake
		case 0xb8:	return SDL_SCANCODE_LALT;		// throw back
		case 0xb6:	return SDL_SCANCODE_RSHIFT;		// look behind
		case 0xa0:	return SDL_SCANCODE_COMMA;
		case 0xa1:	return SDL_SCANCODE_PERIOD;
		case 13:	return SDL_SCANCODE_RETURN;
		case 27:	return SDL_SCANCODE_ESCAPE;
		case 9:		return SDL_SCANCODE_TAB;
		case 0x7f:	return SDL_SCANCODE_BACKSPACE;
		case 0xff:	return SDL_SCANCODE_PAUSE;
		case '=':	return SDL_SCANCODE_EQUALS;
		case '-':	return SDL_SCANCODE_MINUS;
		case 0xd7:	return SDL_SCANCODE_F11;
		case 0xd8:	return SDL_SCANCODE_F12;
		default:	return SDL_SCANCODE_UNKNOWN;
	}
}

// A race being played, not the self-running demo's.
static bool Racing(void)
{
	return gIsInGame && !gIsSelfRunningDemo;
}

// One thing the console said, taken this frame; false to leave it (and what came after it) for the next. The game sees the
// keyboard once a frame, so a key that went down this frame and comes up in it too stays down until the next.
static bool Take(const PimpBoxSaid* said, void* context)
{
	(void) context;
	switch (said->kind)
	{
		case PIMPBOX_SAID_KEY:
		{
			SDL_Scancode s = FromDoomKey(said->key);
			if (s == SDL_SCANCODE_UNKNOWN)
				return true;
			if (!said->down && gDownThisFrame[s])
				return false;
			if (said->down && !gHeld[s])
				gDownThisFrame[s] = true;
			gHeld[s] = said->down;
			return true;
		}
		case PIMPBOX_SAID_CLOSED:
			// A race somebody's playing is paused, with the game's own pause (Esc), if it isn't already.
			if (Racing() && !gGamePaused && !gWePaused)
			{
				gWePaused = true;
				gResumeWanted = false;
				if (!gTapEscape)
					gTapEscape = 2;
			}
			else if (gResumeWanted)
			{
				// Opened and closed again before it carried on: it stays paused, ours still.
				gResumeWanted = false;
				gWePaused = true;
			}
			return true;
		case PIMPBOX_SAID_OPENED:
			// And carries on, if that's what paused it: Esc goes back out of the pause menu. One the player paused stays paused.
			if (gWePaused)
			{
				gWePaused = false;
				if (gTapEscape == 2)
					gTapEscape = 0;				// the game hadn't seen the pause yet: so there's none
				else
					gResumeWanted = true;
			}
			return true;
		default:
			return true;
	}
}

static void TakeWhatsSaid(void)
{
	memset(gDownThisFrame, 0, sizeof(gDownThisFrame));
	PimpBox_Hear(Take, NULL);
	memcpy(gKeys, gHeld, sizeof(gKeys));
	if (gResumeWanted && gTapEscape == 0)
	{
		// Once the pause the window's closing tapped is over (or if the player's carried on already, nothing).
		if (Racing() && gGamePaused)
			gTapEscape = 2;
		gResumeWanted = false;
	}
	if (gTapEscape > 0)
	{
		// Down for a frame, and up for one, so that the game sees it go down.
		gKeys[SDL_SCANCODE_ESCAPE] = gTapEscape == 2;
		gTapEscape--;
	}
}

// ---------------------------------------------------------------------------------------------------------------------
// Drawing: the hidden window, its context, and each frame read back

// OpenGL's numbers for what's beyond 1.1, which Windows' own GL/gl.h stops at. Framebuffer objects' are the same in OpenGL 3.0,
// ARB_framebuffer_object and EXT_framebuffer_object; pixel-pack buffers' the same in 2.1 and ARB_pixel_buffer_object.
#define GL_FRAMEBUFFER_					0x8D40
#define GL_RENDERBUFFER_				0x8D41
#define GL_COLOR_ATTACHMENT0_			0x8CE0
#define GL_DEPTH_ATTACHMENT_			0x8D00
#define GL_DEPTH_STENCIL_ATTACHMENT_	0x821A
#define GL_DEPTH24_STENCIL8_			0x88F0
#define GL_DEPTH_COMPONENT24_			0x81A6
#define GL_RGBA8_						0x8058
#define GL_FRAMEBUFFER_COMPLETE_		0x8CD5
#define GL_BGRA_EXT_					0x80E1
#define GL_PIXEL_PACK_BUFFER_			0x88EB
#define GL_STREAM_READ_					0x88E1
#define GL_READ_ONLY_					0x88B8

typedef void (APIENTRY *GenFn)(GLsizei, GLuint*);
typedef void (APIENTRY *BindFn)(GLenum, GLuint);
typedef void (APIENTRY *StorageFn)(GLenum, GLenum, GLsizei, GLsizei);
typedef void (APIENTRY *AttachFn)(GLenum, GLenum, GLenum, GLuint);
typedef GLenum (APIENTRY *StatusFn)(GLenum);
typedef void (APIENTRY *BufferDataFn)(GLenum, ptrdiff_t, const void*, GLenum);
typedef void* (APIENTRY *MapFn)(GLenum, GLenum);
typedef GLboolean (APIENTRY *UnmapFn)(GLenum);

// The sizes it draws at: the card's, and GDI Generic's, which is as big as that can draw 30 times a second.
#define GPU_ACROSS		640
#define GPU_DOWN		400
#define SOFTWARE_ACROSS	320
#define SOFTWARE_DOWN	200
#define FRAMES_A_SECOND	30

static const wchar_t	kWindowClass[] = L"PimpBoxRock";
static HWND				gWnd;
static HDC				gDC;
static HGLRC			gRC;
static bool				gSoftware;
static int				gAcross = GPU_ACROSS, gDown = GPU_DOWN;
static bool				gFbo;						// drawing into a framebuffer object of its own, not the hidden window
static bool				gBgra = true;				// read back as B, G, R, X, as the console takes it; else R, G, B, X, swapped here
static bool				gPbos;						// frame n is read into gPbo[n % 2], and put up from it at frame n + 1
static GLuint			gPbo[2];
static BindFn			gBindBuffer;
static MapFn			gMapBuffer;
static UnmapFn			gUnmapBuffer;
static uint8_t*			gPixels;					// a frame read back at once, bottom row first
static unsigned long	gFrame;
static char				gWhySoftware[256];			// why it's drawing in software, if it is: said once it's started

// What the context it has says of itself: OpenGL's version, its extensions, and who made it, by a name of a few, never the
// card's own (GL_RENDERER is never looked at, but to tell Windows' own from a card's).
static int				gMajor, gMinor;
static const char*		gVendor = "";

static void WhySoftware(const char* format, ...)
{
	va_list args;
	va_start(args, format);
	vsnprintf(gWhySoftware, sizeof(gWhySoftware), format, args);
	va_end(args);
}

// Every error OpenGL has kept, so that none is left for the game to find; the first of them, or GL_NO_ERROR. A few at most:
// an implementation may keep one for each part of it.
static GLenum DrainErrors(void)
{
	GLenum first = GL_NO_ERROR;
	for (int i = 0; i < 32; i++)
	{
		GLenum e = glGetError();
		if (e == GL_NO_ERROR)
			break;
		if (first == GL_NO_ERROR)
			first = e;
	}
	return first;
}

// A function of OpenGL's beyond 1.1, or NULL. Some drivers answer 1, 2, 3 or -1 for one they haven't got, rather than
// nothing (the OpenGL wiki's "Load OpenGL Functions"), and none of those is a function.
static PROC Find(const char* name)
{
	PROC p = wglGetProcAddress(name);
	intptr_t at = (intptr_t) p;
	return at >= -1 && at <= 3 ? NULL : p;
}

// `base` with OpenGL's suffix for where it came from: "" in core OpenGL, or "EXT", "ARB".
static PROC FindAs(const char* base, const char* suffix)
{
	char name[96];
	snprintf(name, sizeof(name), "%s%s", base, suffix);
	return Find(name);
}

static bool AtLeast(int major, int minor)
{
	return gMajor > major || (gMajor == major && gMinor >= minor);
}

// Whether the context's extensions include `name`, as a whole word.
static bool HasExtension(const char* name)
{
	const char* all = (const char*) glGetString(GL_EXTENSIONS);
	size_t n = strlen(name);
	for (const char* at = all; at && (at = strstr(at, name)) != NULL; at += n)
		if ((at == all || at[-1] == ' ') && (at[n] == ' ' || at[n] == '\0'))
			return true;
	return false;
}

// Who made the OpenGL it has, as one of a few names: what GL_VENDOR says may be more, and none of it is anybody's business.
static const char* VendorOf(const char* says)
{
	static const struct { const char* says; const char* is; } kKnown[] =
	{
		{ "NVIDIA", "NVIDIA" }, { "ATI Technologies", "AMD" }, { "Advanced Micro Devices", "AMD" }, { "AMD", "AMD" },
		{ "Intel", "Intel" }, { "Microsoft", "Microsoft" }, { "Mesa", "Mesa" }, { "X.Org", "Mesa" }, { "Collabora", "Mesa" },
		{ "VMware", "VMware" }, { "Qualcomm", "Qualcomm" }, { "Parallels", "Parallels" }, { "Imagination", "Imagination" },
		{ "ARM", "Arm" }, { "Apple", "Apple" },
	};
	for (size_t i = 0; says && i < sizeof(kKnown) / sizeof(kKnown[0]); i++)
		if (strstr(says, kKnown[i].says))
			return kKnown[i].is;
	return "another vendor";
}

const char* PimpBox_OpenGLVersion(void)
{
	static char version[16];
	snprintf(version, sizeof(version), "%d.%d", gMajor, gMinor);
	return version;
}

const char* PimpBox_OpenGLVendor(void)
{
	return gVendor;
}

// What the context that's just been made current is: its version, from "4.6.0 NVIDIA ..." (4.6), and its vendor.
static void Learn(void)
{
	const char* v = (const char*) glGetString(GL_VERSION);
	char* end = NULL;
	gMajor = v ? (int) strtol(v, &end, 10) : 0;
	gMinor = end && *end == '.' ? (int) strtol(end + 1, NULL, 10) : 0;
	if (gMajor < 1)
		gMajor = 1, gMinor = 1;
	gVendor = VendorOf((const char*) glGetString(GL_VENDOR));
	// GL_BGRA came with 1.2, and to 1.1 as EXT_bgra (which GDI Generic has).
	gBgra = AtLeast(1, 2) || HasExtension("GL_EXT_bgra");
	DrainErrors();
}

// The dev-only switches' falling over: as a graphics driver's crash ends it, with an access violation's exit code, but
// without one (so there's no crash report of Windows' to make).
static void DevFallOver(const char* where)
{
	PimpBox_Say("(dev) falling over %s, as a graphics driver might (--dev-fall)", where);
	TerminateProcess(GetCurrentProcess(), 0xC0000005);
}

static HWND MakeHiddenWindow(int across, int down)
{
	static bool registered;
	if (!registered)
	{
		WNDCLASSW wc = { 0 };
		wc.style = CS_OWNDC;
		wc.lpfnWndProc = DefWindowProcW;
		wc.hInstance = GetModuleHandleW(NULL);
		wc.lpszClassName = kWindowClass;
		registered = RegisterClassW(&wc) != 0;
	}
	// Never WS_VISIBLE, and nothing here ever shows it; a tool window, so that it would have no taskbar button if it were,
	// and one that's never activated.
	HWND wnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, kWindowClass, L"", WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
		0, 0, across, down, NULL, NULL, GetModuleHandleW(NULL), NULL);
	if (!wnd)
		PimpBox_Say("no hidden window for OpenGL (error %lu)", GetLastError());
	return wnd;
}

static void LetGoOfDrawing(void)
{
	if (gRC)
	{
		wglMakeCurrent(NULL, NULL);
		wglDeleteContext(gRC);
	}
	if (gWnd)
		DestroyWindow(gWnd);
	gRC = NULL;
	gDC = NULL;
	gWnd = NULL;
	gFbo = false;
	gPbos = false;
}

// Whether a pixel format is Microsoft's software OpenGL's: generic, and not accelerated.
static bool IsGeneric(HDC dc, int format)
{
	PIXELFORMATDESCRIPTOR p;
	if (!DescribePixelFormat(dc, format, sizeof(p), &p))
		return true;
	return (p.dwFlags & PFD_GENERIC_FORMAT) && !(p.dwFlags & PFD_GENERIC_ACCELERATED);
}

// GDI Generic's deepest double-buffered format for a window.
static int GenericFormat(HDC dc)
{
	int count = DescribePixelFormat(dc, 1, sizeof(PIXELFORMATDESCRIPTOR), NULL);
	int best = 0, bestScore = -1;
	for (int i = 1; i <= count; i++)
	{
		PIXELFORMATDESCRIPTOR p;
		DWORD need = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
		if (!DescribePixelFormat(dc, i, sizeof(p), &p) || (p.dwFlags & need) != need || p.iPixelType != PFD_TYPE_RGBA)
			continue;
		if (!IsGeneric(dc, i) || p.cColorBits < 24 || p.cDepthBits < 16)
			continue;
		int score = p.cColorBits * 4 + p.cDepthBits + p.cAlphaBits;
		if (score > bestScore)
		{
			best = i;
			bestScore = score;
		}
	}
	return best;
}

static bool MakeCurrent(int format)
{
	PIXELFORMATDESCRIPTOR p;
	DescribePixelFormat(gDC, format, sizeof(p), &p);
	if (!SetPixelFormat(gDC, format, &p))
	{
		WhySoftware("the graphics card's OpenGL wouldn't take the hidden window's pixel format (error %lu)", GetLastError());
		PimpBox_Say("OpenGL: its pixel format couldn't be set (error %lu)", GetLastError());
		return false;
	}
	gRC = wglCreateContext(gDC);
	if (!gRC || !wglMakeCurrent(gDC, gRC))
	{
		WhySoftware("the graphics card's OpenGL made it no context (error %lu)", GetLastError());
		PimpBox_Say("OpenGL: no context (error %lu)", GetLastError());
		return false;
	}
	return true;
}

// Whether what's drawn comes back: a colour it's cleared to, read from the middle of the picture as each frame will be (and
// through a pixel-pack buffer, `throughPbo`, when that's how). A window that's never shown may own none of its pixels
// (OpenGL's pixel ownership test), and then what's read is anything; and a driver may get one way of reading wrong.
static bool ReadsBack(bool throughPbo)
{
	DrainErrors();
	glClearColor(0.25f, 0.5f, 0.75f, 1.0f);
	glClear(GL_COLOR_BUFFER_BIT);
	glFinish();
	uint8_t px[4] = { 0 };
	int x = gAcross / 2, y = gDown / 2;
	if (throughPbo)
	{
		gBindBuffer(GL_PIXEL_PACK_BUFFER_, gPbo[0]);
		glReadPixels(0, 0, gAcross, gDown, GL_BGRA_EXT_, GL_UNSIGNED_BYTE, 0);
		const uint8_t* mapped = (const uint8_t*) gMapBuffer(GL_PIXEL_PACK_BUFFER_, GL_READ_ONLY_);
		if (mapped)
		{
			memcpy(px, mapped + ((size_t) y * gAcross + x) * 4, 4);
			gUnmapBuffer(GL_PIXEL_PACK_BUFFER_);
		}
		gBindBuffer(GL_PIXEL_PACK_BUFFER_, 0);
	}
	else
		glReadPixels(x, y, 1, 1, gBgra ? GL_BGRA_EXT_ : GL_RGBA, GL_UNSIGNED_BYTE, px);
	GLenum error = DrainErrors();
	// Back to what OpenGL starts with, and nothing on it.
	glClearColor(0, 0, 0, 0);
	glClear(GL_COLOR_BUFFER_BIT);
	DrainErrors();
	int b = gBgra || throughPbo ? px[0] : px[2], g = px[1], r = gBgra || throughPbo ? px[2] : px[0];
	bool same = abs(r - 64) <= 3 && abs(g - 128) <= 3 && abs(b - 191) <= 3;
	if (error != GL_NO_ERROR || !same)
		PimpBox_Say("OpenGL: what it drew didn't come back %s (error 0x%x, read %d %d %d)", throughPbo ? "through pixel-pack buffers" : gFbo ? "from its framebuffer object" : "from the hidden window", error, r, g, b);
	return error == GL_NO_ERROR && same;
}

// The card draws into a framebuffer object of its own: what a hidden window's back buffer holds is the driver's to decide.
// OpenGL 3.0's, or ARB_framebuffer_object's (the same functions), with depth and stencil in one; or EXT_framebuffer_object's,
// with depth alone (the game draws nothing with stencil).
static bool MakeFbo(void)
{
	const char* suffix = AtLeast(3, 0) || HasExtension("GL_ARB_framebuffer_object") ? "" : HasExtension("GL_EXT_framebuffer_object") ? "EXT" : NULL;
	if (!suffix)
	{
		PimpBox_Say("OpenGL: it has no framebuffer objects (OpenGL %d.%d)", gMajor, gMinor);
		return false;
	}
	GenFn genF = (GenFn) FindAs("glGenFramebuffers", suffix);
	BindFn bindF = (BindFn) FindAs("glBindFramebuffer", suffix);
	GenFn genR = (GenFn) FindAs("glGenRenderbuffers", suffix);
	BindFn bindR = (BindFn) FindAs("glBindRenderbuffer", suffix);
	StorageFn storage = (StorageFn) FindAs("glRenderbufferStorage", suffix);
	AttachFn attach = (AttachFn) FindAs("glFramebufferRenderbuffer", suffix);
	StatusFn status = (StatusFn) FindAs("glCheckFramebufferStatus", suffix);
	if (!genF || !bindF || !genR || !bindR || !storage || !attach || !status)
	{
		PimpBox_Say("OpenGL: it says it has framebuffer objects, but not all their functions");
		return false;
	}
	GLuint fbo = 0, renderbuffers[2] = { 0 };
	genF(1, &fbo);
	bindF(GL_FRAMEBUFFER_, fbo);
	genR(2, renderbuffers);
	bindR(GL_RENDERBUFFER_, renderbuffers[0]);
	storage(GL_RENDERBUFFER_, GL_RGBA8_, gAcross, gDown);
	attach(GL_FRAMEBUFFER_, GL_COLOR_ATTACHMENT0_, GL_RENDERBUFFER_, renderbuffers[0]);
	bindR(GL_RENDERBUFFER_, renderbuffers[1]);
	bool packed = !*suffix;
	storage(GL_RENDERBUFFER_, packed ? GL_DEPTH24_STENCIL8_ : GL_DEPTH_COMPONENT24_, gAcross, gDown);
	attach(GL_FRAMEBUFFER_, packed ? GL_DEPTH_STENCIL_ATTACHMENT_ : GL_DEPTH_ATTACHMENT_, GL_RENDERBUFFER_, renderbuffers[1]);
	GLenum s = status(GL_FRAMEBUFFER_);
	if (s == GL_FRAMEBUFFER_COMPLETE_)
	{
		glDrawBuffer(GL_COLOR_ATTACHMENT0_);
		glReadBuffer(GL_COLOR_ATTACHMENT0_);
		gFbo = DrainErrors() == GL_NO_ERROR;
		gFbo = gFbo && ReadsBack(false);
	}
	else
		PimpBox_Say("OpenGL: its framebuffer object is incomplete (0x%x)", s);
	if (!gFbo)
	{
		// The window's own, then: what's made is left, a few objects the driver frees with the context.
		bindF(GL_FRAMEBUFFER_, 0);
		glDrawBuffer(GL_BACK);
		glReadBuffer(GL_BACK);
	}
	DrainErrors();
	return gFbo;
}

// Two pixel-pack buffers, if it has them (OpenGL 2.1, or ARB_ or EXT_pixel_buffer_object, with buffer objects' functions,
// 1.5's or ARB_vertex_buffer_object's), and they read back what's drawn.
static bool MakePbos(void)
{
	const char* suffix = AtLeast(1, 5) ? "" : HasExtension("GL_ARB_vertex_buffer_object") ? "ARB" : NULL;
	bool packing = AtLeast(2, 1) || HasExtension("GL_ARB_pixel_buffer_object") || HasExtension("GL_EXT_pixel_buffer_object");
	if (!suffix || !packing || !gBgra)
	{
		PimpBox_Say("OpenGL: it has no pixel-pack buffers (OpenGL %d.%d)", gMajor, gMinor);
		return false;
	}
	GenFn gen = (GenFn) FindAs("glGenBuffers", suffix);
	BufferDataFn data = (BufferDataFn) FindAs("glBufferData", suffix);
	gBindBuffer = (BindFn) FindAs("glBindBuffer", suffix);
	gMapBuffer = (MapFn) FindAs("glMapBuffer", suffix);
	gUnmapBuffer = (UnmapFn) FindAs("glUnmapBuffer", suffix);
	if (!gen || !data || !gBindBuffer || !gMapBuffer || !gUnmapBuffer)
	{
		PimpBox_Say("OpenGL: it says it has pixel-pack buffers, but not all their functions");
		return false;
	}
	gen(2, gPbo);
	for (int i = 0; i < 2; i++)
	{
		gBindBuffer(GL_PIXEL_PACK_BUFFER_, gPbo[i]);
		data(GL_PIXEL_PACK_BUFFER_, (ptrdiff_t) gAcross * gDown * 4, NULL, GL_STREAM_READ_);
	}
	gBindBuffer(GL_PIXEL_PACK_BUFFER_, 0);
	if (DrainErrors() != GL_NO_ERROR)
	{
		PimpBox_Say("OpenGL: its pixel-pack buffers couldn't be made");
		return false;
	}
	return ReadsBack(true);
}

// The graphics card's OpenGL, if there is one, and what's drawn with it comes back: false, with nothing left made, if not,
// and why in gWhySoftware.
static bool StartWithTheCard(void)
{
	gAcross = GPU_ACROSS;
	gDown = GPU_DOWN;
	if (gOptions.devNoCard)
	{
		WhySoftware("it was told there's no graphics card's OpenGL (--dev-no-card)");
		return false;
	}
	// From here, falling over is the card's doing, not the game's data's: the console can tell the one from the other.
	PimpBox_Say("trying gpu");
	if (gOptions.devFall == PIMPBOX_DEV_FALL_CARD_START)
		DevFallOver("as the card's OpenGL starts");
	gWnd = MakeHiddenWindow(gAcross, gDown);
	if (!gWnd)
	{
		WhySoftware("there's no hidden window for the graphics card's OpenGL");
		return false;
	}
	gDC = GetDC(gWnd);
	PIXELFORMATDESCRIPTOR want = { sizeof(want), 1, PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER, PFD_TYPE_RGBA, 32 };
	want.cAlphaBits = 8;
	want.cDepthBits = 24;
	want.cStencilBits = 8;
	want.iLayerType = PFD_MAIN_PLANE;
	int format = ChoosePixelFormat(gDC, &want);
	// Where there's no driver (a PC without one, or an LPAC, which can't reach it), what Windows offers is its own.
	if (!format || IsGeneric(gDC, format))
	{
		WhySoftware("there's no graphics card's OpenGL to be had here: no driver for one, or none it can reach");
		PimpBox_Say("OpenGL: there's no graphics card's to be had here (no driver, or none it can reach), only Windows' own");
		LetGoOfDrawing();
		return false;
	}
	if (!MakeCurrent(format))
	{
		LetGoOfDrawing();
		return false;
	}
	const char* renderer = (const char*) glGetString(GL_RENDERER);
	if (!renderer || strcmp(renderer, "GDI Generic") == 0)
	{
		WhySoftware("the graphics card's pixel format came with Windows' own OpenGL");
		PimpBox_Say("OpenGL: the card's pixel format came with Windows' own drawing, not the card's");
		LetGoOfDrawing();
		return false;
	}
	Learn();
	if (gOptions.devNoFbo)
		PimpBox_Say("OpenGL: (dev) no framebuffer objects, as it was told (--dev-no-fbo)");
	if (gOptions.devNoFbo || !MakeFbo())
	{
		// Its back buffer, then: on some drivers, a hidden window's has nothing of what's drawn to give back.
		glReadBuffer(GL_BACK);
		DrainErrors();
		if (!ReadsBack(false))
		{
			WhySoftware("what the graphics card's OpenGL %d.%d (%s's) drew never came back, from a framebuffer object or the hidden window", gMajor, gMinor, gVendor);
			LetGoOfDrawing();
			return false;
		}
	}
	if (gOptions.devNoPbo)
		PimpBox_Say("OpenGL: (dev) no pixel-pack buffers, as it was told (--dev-no-pbo)");
	gPbos = !gOptions.devNoPbo && MakePbos();
	return true;
}

// Microsoft's software OpenGL 1.1, on a window of the small size.
static bool StartInSoftware(void)
{
	gAcross = SOFTWARE_ACROSS;
	gDown = SOFTWARE_DOWN;
	gWnd = MakeHiddenWindow(gAcross, gDown);
	if (!gWnd)
		return false;
	gDC = GetDC(gWnd);
	int format = GenericFormat(gDC);
	if (!format)
	{
		PimpBox_Say("OpenGL: not even Windows' own here (error %lu)", GetLastError());
		return false;
	}
	if (!MakeCurrent(format))
		return false;
	Learn();
	glReadBuffer(GL_BACK);
	DrainErrors();
	gSoftware = true;
	// It's all there is: if what it draws doesn't come back, that's said, and it draws all the same.
	ReadsBack(false);
	return true;
}

static HANDLE			gTimer;
static LARGE_INTEGER	gFrequency;
static LONGLONG			gNextDue;

static LONGLONG Now(void)
{
	LARGE_INTEGER t;
	QueryPerformanceCounter(&t);
	return t.QuadPart;
}

// Strict handle checks from here on: a handle that isn't one ends the process. The console starts ROCK without them and they're
// turned on here, once OpenGL has started, as Chromium and Firefox do for their GPU processes: a graphics driver may trip them
// while it starts. Once on, nothing can turn them off.
static void StrictHandlesFromNow(void)
{
	PROCESS_MITIGATION_STRICT_HANDLE_CHECK_POLICY strict = { 0 };
	strict.RaiseExceptionOnInvalidHandleReference = 1;
	strict.HandleExceptionsPermanentlyEnabled = 1;
	if (SetProcessMitigationPolicy(ProcessStrictHandleCheckPolicy, &strict, sizeof(strict)))
		PimpBox_Say("strict handle checks: on");
	else
		PimpBox_Say("strict handle checks: couldn't be turned on (error %lu)", GetLastError());
}

static bool StartDrawing(void)
{
	if (gOptions.gl == PIMPBOX_GL_SOFTWARE)
		WhySoftware("it was told to (--gl software)");
	bool started = (gOptions.gl != PIMPBOX_GL_SOFTWARE && StartWithTheCard()) || (gOptions.gl != PIMPBOX_GL_GPU && StartInSoftware());
	StrictHandlesFromNow();
	if (!started)
	{
		PimpBox_Say("OpenGL: nothing to draw with");
		return false;
	}
	// The interface's words, exactly: which, the size, and then how (pimpbox-games-interface.md).
	if (gSoftware)
		PimpBox_Say("software, because %s", gWhySoftware[0] ? gWhySoftware : "it's all there is");
	PimpBox_Say("drawing %s %dx%d", gSoftware ? "software" : "gpu", gAcross, gDown);
	PimpBox_Say("OpenGL %d.%d, from %s: %s, read back %s", gMajor, gMinor, gVendor,
		gSoftware ? "Windows' own, on the hidden window" : gFbo ? "into a framebuffer object" : "on the hidden window's back buffer",
		gPbos ? "through pixel-pack buffers" : "as each frame's finished");
	gPixels = (uint8_t*) malloc((size_t) gAcross * gDown * 4);
	QueryPerformanceFrequency(&gFrequency);
	gTimer = CreateWaitableTimerExW(NULL, NULL, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
	gNextDue = Now();
	return gPixels != NULL;
}

// The frame just drawn, up for the console. With pixel-pack buffers, this one's read into one while the one before, long
// finished, comes out of the other. An error in that is let go here, never left for the game; and pixel-pack buffers that
// fail are let go of, for reading each frame back at once.
static void PutUpFrame(void)
{
	// What the game left (it's had its look: it checks straight after what it does) isn't read back's.
	DrainErrors();
	bool mapped = true;
	if (gPbos)
	{
		gBindBuffer(GL_PIXEL_PACK_BUFFER_, gPbo[gFrame % 2]);
		glReadPixels(0, 0, gAcross, gDown, GL_BGRA_EXT_, GL_UNSIGNED_BYTE, 0);
		if (gFrame > 0)
		{
			gBindBuffer(GL_PIXEL_PACK_BUFFER_, gPbo[(gFrame + 1) % 2]);
			const uint8_t* last = (const uint8_t*) gMapBuffer(GL_PIXEL_PACK_BUFFER_, GL_READ_ONLY_);
			mapped = last != NULL;
			if (last)
			{
				PimpBox_PutPicture(last, gAcross, gDown);
				gUnmapBuffer(GL_PIXEL_PACK_BUFFER_);
			}
		}
		gBindBuffer(GL_PIXEL_PACK_BUFFER_, 0);
	}
	else
	{
		glReadPixels(0, 0, gAcross, gDown, gBgra ? GL_BGRA_EXT_ : GL_RGBA, GL_UNSIGNED_BYTE, gPixels);
		if (!gBgra)
			for (size_t i = 0; i < (size_t) gAcross * gDown * 4; i += 4)
			{
				uint8_t r = gPixels[i];
				gPixels[i] = gPixels[i + 2];
				gPixels[i + 2] = r;
			}
		PimpBox_PutPicture(gPixels, gAcross, gDown);
	}
	GLenum err = DrainErrors();
	if (gPbos && (err != GL_NO_ERROR || !mapped))
	{
		gPbos = false;
		PimpBox_Say("OpenGL: reading back through pixel-pack buffers failed (error 0x%x%s): each frame is read back as it's finished from now on", err, mapped ? "" : ", nothing mapped");
	}
	else if (err != GL_NO_ERROR)
	{
		static int said;
		if (said++ < 3)
			PimpBox_Say("OpenGL: reading a frame back: error 0x%x", err);
	}
	gFrame++;
}

// The next frame is due a 30th of a second after this one was, or now if it's late.
static void Pace(void)
{
	LONGLONG period = gFrequency.QuadPart / FRAMES_A_SECOND;
	gNextDue += period;
	LONGLONG now = Now();
	if (gNextDue <= now)
	{
		gNextDue = now;
		return;
	}
	LARGE_INTEGER due = { .QuadPart = -(LONGLONG) ((gNextDue - now) * 10000000.0 / gFrequency.QuadPart) };
	if (gTimer && SetWaitableTimer(gTimer, &due, 0, NULL, NULL, FALSE))
		WaitForSingleObject(gTimer, INFINITE);
	else
		Sleep((DWORD) ((gNextDue - now) * 1000 / gFrequency.QuadPart));
}

// ---------------------------------------------------------------------------------------------------------------------
// SDL, as far as the game and Pomme call on it

bool SDL_Init(SDL_InitFlags flags) { (void) flags; return true; }
bool SDL_InitSubSystem(SDL_InitFlags flags) { (void) flags; return true; }
void SDL_QuitSubSystem(SDL_InitFlags flags) { (void) flags; }
void SDL_Quit(void) {}
bool SDL_SetAppMetadata(const char* a, const char* b, const char* c) { (void) a; (void) b; (void) c; return true; }
void SDL_SetLogPriorities(SDL_LogPriority p) { (void) p; }
const char* SDL_GetError(void) { return "(ROCK's stand-in for SDL has nothing more to say)"; }
const char* SDL_GetRevision(void) { return "ROCK's stand-in"; }
const char* SDL_GetCurrentVideoDriver(void) { return "rock"; }

void SDL_Log(const char* fmt, ...)
{
	va_list args;
	va_start(args, fmt);
	SayLine("game: ", fmt, args);
	va_end(args);
}

void SDL_LogError(int category, const char* fmt, ...)
{
	(void) category;
	va_list args;
	va_start(args, fmt);
	SayLine("game: error: ", fmt, args);
	va_end(args);
}

// No boxes: what one would say goes to stderr (where the game's already said it, as an alert, so this is only the title).
bool SDL_ShowSimpleMessageBox(SDL_MessageBoxFlags flags, const char* title, const char* message, SDL_Window* window)
{
	(void) flags; (void) window; (void) message;
	PimpBox_Say("(a message box, never shown: %s)", title ? title : "");
	return true;
}

// The C library's, by SDL's names.
int SDL_abs(int x) { return abs(x); }
double SDL_atof(const char* s) { return atof(s); }
void* SDL_malloc(size_t n) { return malloc(n); }
void* SDL_calloc(size_t n, size_t s) { return calloc(n, s); }
void* SDL_realloc(void* p, size_t n) { return realloc(p, n); }
void SDL_free(void* p) { free(p); }
int SDL_memcmp(const void* a, const void* b, size_t n) { return memcmp(a, b, n); }
size_t SDL_strlen(const char* s) { return strlen(s); }
size_t SDL_strnlen(const char* s, size_t n) { return strnlen(s, n); }
char* SDL_strchr(const char* s, int c) { return (char*) strchr(s, c); }
int SDL_strncmp(const char* a, const char* b, size_t n) { return strncmp(a, b, n); }
int SDL_vsnprintf(char* text, size_t maxlen, const char* fmt, va_list ap) { return vsnprintf(text, maxlen, fmt, ap); }
int SDL_snprintf(char* text, size_t maxlen, const char* fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	int n = vsnprintf(text, maxlen, fmt, ap);
	va_end(ap);
	return n;
}
int SDL_sscanf(const char* text, const char* fmt, ...)
{
	va_list ap;
	va_start(ap, fmt);
	int n = vsscanf(text, fmt, ap);
	va_end(ap);
	return n;
}

// Time.
bool SDL_GetCurrentTime(SDL_Time* ticks)
{
	FILETIME ft;
	GetSystemTimePreciseAsFileTime(&ft);
	ULONGLONG t = ((ULONGLONG) ft.dwHighDateTime << 32) | ft.dwLowDateTime;
	*ticks = (SDL_Time) ((t - 116444736000000000ULL) * 100ULL);
	return true;
}

bool SDL_TimeToDateTime(SDL_Time ticks, SDL_DateTime* dt, bool localTime)
{
	ULONGLONG t = (ULONGLONG) (ticks / 100) + 116444736000000000ULL;
	FILETIME ft = { (DWORD) t, (DWORD) (t >> 32) };
	SYSTEMTIME utc, st;
	FileTimeToSystemTime(&ft, &utc);
	st = utc;
	if (localTime)
		SystemTimeToTzSpecificLocalTime(NULL, &utc, &st);
	*dt = (SDL_DateTime) { st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, (int) (ticks % 1000000000), st.wDayOfWeek, 0 };
	return true;
}

SDL_Locale** SDL_GetPreferredLocales(int* count) { if (count) *count = 0; return NULL; }

// Mutexes: Pomme's mixer has one.
SDL_Mutex* SDL_CreateMutex(void)
{
	CRITICAL_SECTION* cs = (CRITICAL_SECTION*) malloc(sizeof(CRITICAL_SECTION));
	if (cs)
		InitializeCriticalSection(cs);
	return (SDL_Mutex*) cs;
}
void SDL_LockMutex(SDL_Mutex* m) { if (m) EnterCriticalSection((CRITICAL_SECTION*) m); }
void SDL_UnlockMutex(SDL_Mutex* m) { if (m) LeaveCriticalSection((CRITICAL_SECTION*) m); }
void SDL_DestroyMutex(SDL_Mutex* m) { if (m) { DeleteCriticalSection((CRITICAL_SECTION*) m); free(m); } }

// Sound: a stream that's never pulled, so nothing's ever mixed or played.
static int gStream;
SDL_AudioStream* SDL_OpenAudioDeviceStream(SDL_AudioDeviceID devid, const SDL_AudioSpec* spec, SDL_AudioStreamCallback cb, void* ud)
{
	(void) devid; (void) spec; (void) cb; (void) ud;
	return (SDL_AudioStream*) &gStream;
}
bool SDL_GetAudioStreamFormat(SDL_AudioStream* s, SDL_AudioSpec* src, SDL_AudioSpec* dst)
{
	(void) s;
	SDL_AudioSpec spec = { SDL_AUDIO_S16, 2, 44100 };
	if (src) *src = spec;
	if (dst) *dst = spec;
	return true;
}
SDL_AudioDeviceID SDL_GetAudioStreamDevice(SDL_AudioStream* s) { (void) s; return 1; }
bool SDL_PutAudioStreamData(SDL_AudioStream* s, const void* buf, int len) { (void) s; (void) buf; (void) len; return true; }
bool SDL_ResumeAudioDevice(SDL_AudioDeviceID d) { (void) d; return true; }
void SDL_CloseAudioDevice(SDL_AudioDeviceID d) { (void) d; }

// Gamepads: there are none.
int SDL_AddGamepadMappingsFromFile(const char* file) { (void) file; return 0; }
SDL_JoystickID* SDL_GetJoysticks(int* count) { if (count) *count = 0; return (SDL_JoystickID*) calloc(1, sizeof(SDL_JoystickID)); }
const char* SDL_GetJoystickNameForID(SDL_JoystickID id) { (void) id; return ""; }
bool SDL_IsGamepad(SDL_JoystickID id) { (void) id; return false; }
SDL_Gamepad* SDL_OpenGamepad(SDL_JoystickID id) { (void) id; return NULL; }
void SDL_CloseGamepad(SDL_Gamepad* g) { (void) g; }
bool SDL_GetGamepadButton(SDL_Gamepad* g, SDL_GamepadButton b) { (void) g; (void) b; return false; }
Sint16 SDL_GetGamepadAxis(SDL_Gamepad* g, SDL_GamepadAxis a) { (void) g; (void) a; return 0; }
SDL_JoystickID SDL_GetGamepadID(SDL_Gamepad* g) { (void) g; return 0; }
const char* SDL_GetGamepadName(SDL_Gamepad* g) { (void) g; return ""; }
const char* SDL_GetGamepadStringForAxis(SDL_GamepadAxis a) { (void) a; return ""; }
const char* SDL_GetGamepadStringForButton(SDL_GamepadButton b) { (void) b; return ""; }
bool SDL_SetGamepadPlayerIndex(SDL_Gamepad* g, int i) { (void) g; (void) i; return true; }

// The mouse and its cursor: there's none of either.
static int gCursor;
SDL_Cursor* SDL_CreateSystemCursor(SDL_SystemCursor id) { (void) id; return (SDL_Cursor*) &gCursor; }
SDL_Cursor* SDL_GetCursor(void) { return (SDL_Cursor*) &gCursor; }
bool SDL_SetCursor(SDL_Cursor* c) { (void) c; return true; }
void SDL_DestroyCursor(SDL_Cursor* c) { (void) c; }
bool SDL_ShowCursor(void) { return true; }
bool SDL_HideCursor(void) { return true; }
SDL_MouseButtonFlags SDL_GetMouseState(float* x, float* y) { if (x) *x = 0; if (y) *y = 0; return 0; }

// The keyboard: what the console says.
const bool* SDL_GetKeyboardState(int* numkeys) { if (numkeys) *numkeys = SDL_SCANCODE_COUNT; return gKeys; }
const char* SDL_GetScancodeName(SDL_Scancode s)
{
	static char name[2];
	if (s >= SDL_SCANCODE_A && s <= SDL_SCANCODE_Z)
	{
		name[0] = (char) ('A' + (s - SDL_SCANCODE_A));
		return name;
	}
	return "?";
}

void SDL_PumpEvents(void)
{
	// The hidden window's messages, such as they are: it's never shown, so there are few.
	MSG msg;
	while (gWnd && PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE))
	{
		TranslateMessage(&msg);
		DispatchMessageW(&msg);
	}
	TakeWhatsSaid();
}

bool SDL_PollEvent(SDL_Event* e) { (void) e; return false; }

// Displays: one, the picture's size.
SDL_DisplayID* SDL_GetDisplays(int* count)
{
	SDL_DisplayID* d = (SDL_DisplayID*) calloc(2, sizeof(SDL_DisplayID));
	if (d)
		d[0] = 1;
	if (count)
		*count = d ? 1 : 0;
	return d;
}
bool SDL_GetDisplayUsableBounds(SDL_DisplayID id, SDL_Rect* r) { (void) id; *r = (SDL_Rect) { 0, 0, gAcross, gDown }; return true; }
SDL_DisplayID SDL_GetDisplayForWindow(SDL_Window* w) { (void) w; return 1; }

// The window: the hidden one, and with it the context, so that the game knows its size (the card's, or software's smaller
// one) from the first time it asks.
SDL_Window* SDL_CreateWindow(const char* title, int w, int h, SDL_WindowFlags flags)
{
	(void) title; (void) w; (void) h; (void) flags;
	if (!StartDrawing())
		return NULL;
	static int window;
	return (SDL_Window*) &window;
}
void SDL_DestroyWindow(SDL_Window* w) { (void) w; }
bool SDL_GetWindowSizeInPixels(SDL_Window* win, int* w, int* h) { (void) win; if (w) *w = gAcross; if (h) *h = gDown; return true; }
bool SDL_SetWindowSize(SDL_Window* win, int w, int h) { (void) win; (void) w; (void) h; return true; }
bool SDL_SetWindowPosition(SDL_Window* win, int x, int y) { (void) win; (void) x; (void) y; return true; }
bool SDL_SetWindowFullscreen(SDL_Window* win, bool f) { (void) win; (void) f; return true; }
bool SDL_SyncWindow(SDL_Window* win) { (void) win; return true; }

bool SDL_GL_SetAttribute(SDL_GLAttr attr, int value) { (void) attr; (void) value; return true; }
bool SDL_GL_SetSwapInterval(int interval) { (void) interval; return true; }

SDL_GLContext SDL_GL_CreateContext(SDL_Window* window)
{
	(void) window;
	return (SDL_GLContext) gRC;
}

bool SDL_GL_MakeCurrent(SDL_Window* window, SDL_GLContext context)
{
	(void) window;
	return wglMakeCurrent(context ? gDC : NULL, (HGLRC) context) != FALSE;
}

bool SDL_GL_DestroyContext(SDL_GLContext context)
{
	wglMakeCurrent(NULL, NULL);
	wglDeleteContext((HGLRC) context);
	if ((HGLRC) context == gRC)
		gRC = NULL;
	return true;
}

// The end of a frame. Awake, it goes up for the console, and the next waits its turn. Resting, once the first race is loaded,
// nothing moves until it's woken; before then, it carries on loading, and nothing's put up.
bool SDL_GL_SwapWindow(SDL_Window* window)
{
	(void) window;
	// Dev-only: the first frame drawn is where a driver that can't go on often falls over.
	if (gFrame == 0 && (gOptions.devFall == PIMPBOX_DEV_FALL_ANY || (gOptions.devFall == PIMPBOX_DEV_FALL_CARD && !gSoftware)))
		DevFallOver(gSoftware ? "at its first frame, in software" : "at its first frame with the card");
	if (PimpBox_Resting())
	{
		if (!gLoaded)
			return true;
		PimpBox_WaitUntilWoken();
		gNextDue = Now();
	}
	PutUpFrame();
	Pace();
	return true;
}
