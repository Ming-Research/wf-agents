# What the read of the engine's samples costs

Written before the measurement. The numbers go in the last section once the measurement has run.

## The question

The System page reads what the engine sampled of its own load for the weeks it shows: the sum of each day over the
requests, the processor and the loop, and each route's sum (`store::Samples::read`). The design keeps no sum beside the
rows: a day is summed out of the minute rows by SQL at each read. Does that read, over eight weeks of a store that holds a
year of samples (525,600 rows of `load_samples`, 5,256,000 rows of `request_samples`: about ten routes asked of in every
minute), take no more than 100 ms (median of three reads on CI's machine)?

The daily slots and works are worked out of the works' records for each day of the span (`Occupancy::of` in each day's
window): does that, over 300 days of a crowd of 40,000 stretches, take no more than 100 ms?

## The comparison and what rejects the design

- Over 100 ms for the SQL: a sum of each minute's requests is kept in `load_samples` (the rows `request_samples` hold are
  then read only for the table by route), and the day's sum is read from it.
- Over 100 ms for the days of the works: the daily figures are worked out for the latest days only.
- Under both: the design stands as it is.

## What was measured

The one-off tests `measure_the_read_of_eight_weeks_in_a_year_of_samples` (`store`) and
`measure_the_crowd_over_each_day_of_a_long_span` (`web`) built the data and timed the reads on the commit that held them;
each ended in a panic that says its numbers, so that the run reports them. Both were removed in the change that records
this.

## Result

(to be written)
