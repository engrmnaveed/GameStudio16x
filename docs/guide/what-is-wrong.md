# What is wrong, and where

**Problems** lists everything the engine reports when it checks the project, with the file and the line. The
files are the game: a **scene** file sets up one part of it, and a **prefab** file describes a reusable thing
a scene places, such as a house.

![A short clip: River Town has no problems. A wrong name is saved in a scene file and three errors appear. One is clicked and its line is shown. The name is fixed and the list empties.](clips/mistake-in-problems.gif)

*Recorded answers: a wrong prefab name, `hause`, in River Town's `scenes/valley.toml`. The change is played
back from a recording.
[What happens, in words](clips/mistake-in-problems.txt).*

## The list

Problems are grouped by file, in the order the engine gave them. Each shows how serious it is (**error**,
**warning** or **note**), the engine's code, such as `E0201`, the line and column, and the message.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/problems.png">
  <img src="images/problems-light.png" alt="Problems with three errors in scenes/valley.toml. The first is selected: unknown prefab hause, with the hint did you mean house, what the code E0201 means, and the file's lines with line 313 marked.">
</picture>

*Recorded answers: the same wrong name.*

## One problem

Click a problem to see:

- the **hint from the engine**, such as ``did you mean `house`?``;
- **what the code means**, in the engine's own explanation;
- **the place**: the file's text around the line, with the line marked and a caret under the column.
  **Show the whole file** shows the rest.

The studio only reads the file. It does not edit it.

**Ask the agent about this problem** opens [Agent](work-with-your-agent.md) with the problem pointed at and
the box ready for your words.

## It follows your files

You do not need to press anything. When a file changes, whether you save it or your agent does, the studio
checks again. In the acceptance run on River Town, a mistake typed into a scene showed up in 78 ms and
cleared in 67 ms (Apple M5 Pro, macOS).

The number beside **Problems** on the left is the count of errors. The line at the foot says the same and
names the file that changed last.

## When nothing is wrong

![Problems with a green tick and the words No problems, and below it Checked: 3 scenes, 10 prefabs, 7 playtests.](images/problems-clean.png)

*Recorded answers: River Town as it is.*

The studio says **No problems** and what the engine looked at. Click a line, such as `3 scenes`, to see the
names.

No problems does not mean the game still does what it should. That is what
[playtests](does-it-still-work.md) are for: files that play the game by themselves and check it.

## A problem can stop playtests

A mistake in a scene can stop the playtests that use that scene from loading. They then count as failed,
and **Playtests** lists the reasons. With the wrong name above, River Town goes from `7 playtests pass` to
`5 of 7 playtests fail`.

---

Next: [Does it still work?](does-it-still-work.md) · [Guide](README.md)
