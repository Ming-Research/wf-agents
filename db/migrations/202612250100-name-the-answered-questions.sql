-- The questions agents asked that have answers, read as one, so that what was settled can be searched for.
CREATE VIEW answered_questions (
    project, -- The project of the item the question was asked in.
    item, -- The number of that item.
    title, -- Its title as it was added.
    question, -- The question's name.
    answered_by, -- Who answered, as `acted.by` says it; null where not known. A session may give the owner's answer.
    asked, -- The version that was answered, whole: what was asked, its options and the recommendation.
    answered, -- The answer: the option taken, and why where a reason was given.
    asked_again -- 1 where the question was asked anew after this answer and is still open, so it may not stand.
) AS
-- A version of a question or of an answer has its text in `contents` as the version at the next place. Each join is a
-- CROSS JOIN so that `contents` is read only by its index, for the questions agents asked: a text the engine asked can
-- be over the bound on a value, and a query that reads it fails.
WITH latest AS (SELECT work, question, max(at) AS at FROM answers GROUP BY work, question)
SELECT items.project, items.number, items.title, answers.question, acted.by, asked.content, reply.content,
    (SELECT n.at > questions.at AND n.withdrawn = 0 FROM questions AS n
     WHERE n.work = answers.work AND n.name = answers.question ORDER BY n.at DESC LIMIT 1)
FROM latest
CROSS JOIN answers ON answers.work = latest.work AND answers.at = latest.at
CROSS JOIN questions ON questions.work = answers.work AND questions.at = answers.version AND questions.engine = 0
CROSS JOIN works ON works.number = answers.work
CROSS JOIN items ON items.number = works.item
CROSS JOIN contents AS asked ON asked.work = answers.work AND asked.version = questions.at + 1
CROSS JOIN contents AS reply ON reply.work = answers.work AND reply.version = answers.at + 1
LEFT JOIN acted ON acted.work = answers.work AND acted.place = answers.at;
