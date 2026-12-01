# See the game run

**Live view** runs your game inside the studio's window. You can play it. It opens when you open a project.

![A short clip of Live view replaying the playtest hamlet on a copy of River Town: a road is laid tap by tap, then four houses, a well and a farm, while a pointer shows where each tap lands.](clips/play-in-live-view.gif)

*A replay, not live play: the engine's own player on a copy of River Town, playing back the taps recorded in
the playtest `hamlet`, one step at a time. The pointer is drawn where each tap lands. Playing by hand looks
the same, except that the game runs on by itself, its button reads **Pause** and the list at the top says
**Play live**. The studio around it is on recorded answers.
[What happens, in words](clips/play-in-live-view.txt).*

## Play

Click the game to give it the keyboard. Then play as a player would. In River Town, click the ground to
lay a road, or pick a building in the game's toolbar first.

The player has its own buttons under the game: **Pause**, **Step** (one frame), **Restart**, the camera
arrows and turns, **View** and **Home** (the camera). A panel beside it lists the keys. Above the buttons
are the frame number and the state hash: a short code of the whole game at this frame.

The studio adds a **Restart** button of its own at the top. It loads the game again from the start.

The game reloads by itself when the project's files change.

## Replay a playtest

The list at the top says **Play live**. Choose **Replay:** and a playtest's name to watch that playtest
drive the game. A playtest is a file in the project that plays the game by itself. You can also click
**Watch in Live view** on a playtest in [Playtests](does-it-still-work.md).

![Live view replaying the playtest hamlet: four houses, a well, a road and a farm. Under the game, frame 71, state 182c90eca3fc7328, and the player's controls. Beside it, the player's lists of problems and events.](images/live.png)

*The playtest `hamlet` replayed and stopped at its last frame, 71, with state `182c90eca3fc7328`. A running
game, drawn by the engine's CPU renderer. The script stopped it there for a steady picture.*

## What draws the game

The game is the engine's own web player, served from your machine only. It draws with WebGPU where the
window supports it and with the engine's CPU renderer where it does not, and says which in a line under the
game. Both give the same picture and the same state. The CPU renderer is slower.

## Good to know

- The player has its own lists of problems and events. The studio's own [Problems](what-is-wrong.md) and
  [World](why-did-the-game-do-that.md) are the fuller ones.
- The studio cannot tell which frame you are looking at in Live view. World has its own frame, which you
  choose there.

---

Next: [What is wrong, and where](what-is-wrong.md) · [Guide](README.md)
