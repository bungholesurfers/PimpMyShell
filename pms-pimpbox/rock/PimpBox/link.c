// ROCK's link to the PIMPBOX's console (pms-pimpbox.exe), written in C of its own from the interface the console documents
// (pms-pimpbox/LINK.md): none of the console's code is in here, and none of this is in the console. The
// two are separate programs, side by side, that share a block of memory and a pipe.
//
// - Pictures go up in the shared memory whose handle the game was given (--pictures): a 64-byte header, then two slots.
// - What's done at the console's window comes down stdin, 8 bytes a record, heard on a thread of its own. Rest and Wake
//   take effect at once; the rest waits for the game to ask. stdin closing ends the game, there and then.
//
// Part of ROCK, a modified Cro-Mag Rally, under CC BY-NC-SA 4.0 as the game is: see ../LICENSE.md and ../NOTICE.md.

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <string.h>

#include "pimpbox.h"

// ---------------------------------------------------------------------------------------------------------------------
// The pictures

// The header, by its offsets: how many pictures there have been (the newest is in slot count % 2), the header's version
// (1: each slot says its picture's size), how big a slot is, and each slot's picture's size, across and down.
#define COUNT_AT		0
#define VERSION_AT		8
#define SLOT_BYTES_AT	12
#define SIZES_AT		16
#define HEADER_BYTES	64

static uint8_t*		gView;
static uint32_t		gSlotBytes;

static uint32_t Word(int at)
{
	return *(volatile uint32_t*) (gView + at);
}

static void SetWord(int at, uint32_t value)
{
	*(volatile uint32_t*) (gView + at) = value;
}

static bool MapPictures(uintptr_t handle)
{
	gView = (uint8_t*) MapViewOfFile((HANDLE) handle, FILE_MAP_ALL_ACCESS, 0, 0, 0);
	if (!gView)
	{
		PimpBox_Say("its pictures' memory couldn't be mapped (error %lu)", GetLastError());
		return false;
	}
	MEMORY_BASIC_INFORMATION mapped;
	SIZE_T size = VirtualQuery(gView, &mapped, sizeof(mapped)) ? mapped.RegionSize : 0;
	uint32_t version = size >= HEADER_BYTES ? Word(VERSION_AT) : 0;
	gSlotBytes = Word(SLOT_BYTES_AT);
	// Version 1 is the first to say a slot's size and each picture's: one before it took 640x400 pictures and no other.
	if (version < 1 || gSlotBytes == 0 || HEADER_BYTES + 2 * (SIZE_T) gSlotBytes > size)
	{
		PimpBox_Say("its pictures' memory isn't what it knows (version %u, slots of %u bytes, %zu bytes in all)", version, gSlotBytes, size);
		return false;
	}
	return true;
}

void PimpBox_PutPicture(const uint8_t* bottomFirst, int across, int down)
{
	if (!gView || across < 1 || down < 1)
		return;
	size_t row = (size_t) across * 4;
	if (row * down > gSlotBytes)
	{
		static bool said;
		if (!said)
			PimpBox_Say("a picture of %dx%d is too big for its slots of %u bytes: none is put up", across, down, gSlotBytes);
		said = true;
		return;
	}
	// The game is the only one that counts: the console sets it to 0 before the game starts, and only reads it after.
	uint64_t n = *(volatile uint64_t*) (gView + COUNT_AT) + 1;
	int slot = (int) (n % 2);
	uint8_t* to = gView + HEADER_BYTES + (size_t) slot * gSlotBytes;
	// OpenGL's rows come bottom first, and the console takes them top first. Each pixel is B, G, R and a fourth byte the
	// console doesn't look at, as OpenGL's BGRA is.
	for (int y = 0; y < down; y++)
		memcpy(to + (size_t) y * row, bottomFirst + (size_t) (down - 1 - y) * row, row);
	SetWord(SIZES_AT + slot * 8, (uint32_t) across);
	SetWord(SIZES_AT + slot * 8 + 4, (uint32_t) down);
	// The count last, and after everything above: the console's sure of a picture once it sees its number.
	InterlockedExchange64((volatile LONG64*) (gView + COUNT_AT), (LONG64) n);
}

// ---------------------------------------------------------------------------------------------------------------------
// What the console says

#define RECORD_KEY		1
#define RECORD_MOUSE	2
#define RECORD_OPENED	3
#define RECORD_CLOSED	4
#define RECORD_REST		5
#define RECORD_WAKE		6

// Enough for any typing while a track loads; one more than this is let go (and said, once).
#define MOST_HEARD		1024

static CRITICAL_SECTION	gLock;
static PimpBoxSaid		gHeard[MOST_HEARD];
static int				gHeardCount;
static HANDLE			gAwake;			// set while it's awake; it starts resting

static void Keep(const PimpBoxSaid* said)
{
	EnterCriticalSection(&gLock);
	if (gHeardCount < MOST_HEARD)
		gHeard[gHeardCount++] = *said;
	else
	{
		static bool full;
		if (!full)
			PimpBox_Say("more was said than it could keep: some of it went unheard");
		full = true;
	}
	LeaveCriticalSection(&gLock);
}

static DWORD WINAPI Listen(LPVOID unused)
{
	(void) unused;
	HANDLE in = GetStdHandle(STD_INPUT_HANDLE);
	for (;;)
	{
		uint8_t b[8];
		DWORD got = 0, total = 0;
		while (total < sizeof(b) && ReadFile(in, b + total, sizeof(b) - total, &got, NULL) && got > 0)
			total += got;
		if (total < sizeof(b))
			break;
		int32_t x = (int32_t) ((uint32_t) b[4] | ((uint32_t) b[5] << 8) | ((uint32_t) b[6] << 16) | ((uint32_t) b[7] << 24));
		PimpBoxSaid said = { 0 };
		switch (b[0])
		{
			case RECORD_KEY:
				said.kind = PIMPBOX_SAID_KEY;
				said.down = b[1] != 0;
				said.key = x & 0xff;
				Keep(&said);
				break;
			case RECORD_OPENED:
				said.kind = PIMPBOX_SAID_OPENED;
				Keep(&said);
				break;
			case RECORD_CLOSED:
				said.kind = PIMPBOX_SAID_CLOSED;
				Keep(&said);
				break;
			case RECORD_REST:
				ResetEvent(gAwake);
				break;
			case RECORD_WAKE:
				SetEvent(gAwake);
				break;
			default:
				// The mouse (ROCK has no use for it), and any kind it doesn't know: still 8 bytes, and skipped.
				break;
		}
	}
	// The console's gone, or is ending it: so is the game, at once. Nothing's lost by not ending tidily (what it keeps, it
	// wrote to its saves folder as it went), and a thread inside the graphics driver is never left holding what the driver's
	// own ending would wait for.
	PimpBox_Say("stdin closed: the game ends");
	TerminateProcess(GetCurrentProcess(), 0);
	return 0;
}

bool PimpBox_Link(uintptr_t pictures)
{
	InitializeCriticalSection(&gLock);
	gAwake = CreateEventW(NULL, TRUE, FALSE, NULL);
	if (!gAwake || !MapPictures(pictures))
		return false;
	HANDLE listening = CreateThread(NULL, 64 * 1024, Listen, NULL, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL);
	if (!listening)
	{
		PimpBox_Say("couldn't start listening to stdin (error %lu)", GetLastError());
		return false;
	}
	CloseHandle(listening);
	return true;
}

bool PimpBox_Resting(void)
{
	return WaitForSingleObject(gAwake, 0) != WAIT_OBJECT_0;
}

void PimpBox_WaitUntilWoken(void)
{
	WaitForSingleObject(gAwake, INFINITE);
}

void PimpBox_Hear(bool (*take)(const PimpBoxSaid* said, void* context), void* context)
{
	EnterCriticalSection(&gLock);
	int taken = 0;
	while (taken < gHeardCount && take(&gHeard[taken], context))
		taken++;
	memmove(gHeard, gHeard + taken, (size_t) (gHeardCount - taken) * sizeof(gHeard[0]));
	gHeardCount -= taken;
	LeaveCriticalSection(&gLock);
}
