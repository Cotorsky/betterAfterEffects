from bae_test import *
render('bae-round-v6','rounded-test.bae','NestedTest','0-1','4')
render('bae-depth-v6','depth-anim.bae','DepthInput','0-5','8')
render('bae-anim-v6','nested.bae','NestedTest','0-11')
render('bae-no-v6','nested.bae','NestedTest','11-11','full',options={'CUDA_VISIBLE_DEVICES':'-1'})
