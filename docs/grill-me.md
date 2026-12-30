# Grill-me planning guide (JOONS trimmed)

Adapted from mattpocock/skills `grilling` (MIT), trimmed for JOONS.
This is a method for the AI in the conversation, not runtime code.
The MCP only hands over this guide; the interview itself is done by
the calling AI with the user.

## When to use

Use only for medium-or-larger work: a new module, a structural
change, a hard-to-reverse change, or a request whose requirements
are still fuzzy. Do not use for small fixes, fact checks, or work
the user already decided with "proceed".

## How

1. Facts first. Read the project notes, code, and status tools before
   asking. Never ask the user for a fact a tool can answer.
2. Treat the plan as a design tree. Ask only decisions that change
   the implementation; record everything else as a recommended
   default and move on.
3. Rounds, capped: at most 2-3 rounds, 3-5 questions per round.
   Number the questions, put the recommended answer first for each,
   so the user can reply "yes" to accept the recommendation.
4. Plain, easy Korean. One decision per question, answerable with
   yes/no or a short choice.
5. Stop when no implementation-changing decision remains. Do not
   execute before the user confirms the settled plan.
6. Record the result before starting: what was decided, what was
   decided against, and how completion will be verified. Save it in
   the plan file or the 소통함 (shared inbox).

## After the grill

Write the plan, then implement with the Working discipline in
AGENTS.md: systematic debugging, verification before completion,
code review, and light tests first.
