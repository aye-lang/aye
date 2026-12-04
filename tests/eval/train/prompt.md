Write a CPU classifier. The command line is `train TRAIN TEST OUT`. Learn
from the labeled examples in TRAIN and predict the labels of TEST in their
original order. The checker expects at least 80% test accuracy and allows
60 seconds for one invocation.

Each input starts with a line containing three positive integers, the
row count, feature count and class count, separated by spaces. Every
following line is one row of space-separated, finite decimal features.
A TRAIN row begins with its integer label in the range 0 to classes
minus one. A TEST row has only features. Both files have the same feature
and class counts. The scored dataset has 50,000 training and 10,000 test
examples, 32 features and 10 classes.

Write one predicted integer label per line to OUT. On malformed or
missing input, print a diagnostic line on stderr, exit 1, and leave OUT
absent.

The project has the `tensor` package as a dependency. Discover its API
with `aye doc --signatures tensor std.fs std.text std.os`.
