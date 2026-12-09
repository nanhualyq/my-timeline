/* SYNTHETIC FIXTURE — not a capture of X's front end (see design.md).
 *
 * Minified in the shape X writes it: operations in one bundle, each carrying
 * its own query id beside its name, and several of them in the file. What is
 * asserted is that the id picked up is the one beside HomeLatestTimeline and
 * not the one belonging to whichever operation was written first.
 */
!function(){"use strict";
var e={queryId:"f0RMer1111AAAA",operationName:"Followers",metadata:{},variables:{count:20}};
var t={queryId:"f0RMer2222BBBB",operationName:"HomeTimeline",metadata:{},variables:{count:20}};
var n={queryId:"f0RMer3333CCCC",operationName:"HomeLatestTimeline",metadata:{featureSwitches:["a","b"]},variables:{count:20}};
var r={queryId:"f0RMer4444DDDD",operationName:"Bookmarks",metadata:{},variables:{count:20}};
}();
